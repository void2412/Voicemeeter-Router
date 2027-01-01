//! Plays the sounds of the mic trays. Windows converts all accepted files itself, so they are only taken apart and checked.
//! Measured in research.md of spec 007, 4.

use crate::app::TITLE;
use crate::mics::{self, Sound};
use std::cell::OnceCell;
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::Duration;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize};
use windows::core::HSTRING;

/// The part that the application needs, so that it can be tested in silence.
pub trait Sounds {
    fn play(&self, sound: Sound);
}

/// A WAV file that Windows can play.
#[derive(Debug, PartialEq)]
struct Wav {
    tag: u16,
    channels: u16,
    rate: u32,
    bits: u16,
    /// Whole frames.
    data: Vec<u8>,
}

const PCM: u16 = 1;
const FLOAT: u16 = 3;
/// The real one comes later in the file.
const EXTENSIBLE: u16 = 0xfffe;
/// What comes after it then.
const GUID_END: [u8; 14] = [0, 0, 0, 0, 0x10, 0, 0x80, 0, 0, 0xaa, 0, 0x38, 0x9b, 0x71];
const SECONDS: u64 = 60;
/// More than 60 seconds of the largest format.
const LARGEST_FILE: u64 = 100 << 20;

fn read(path: &Path) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    file.take(LARGEST_FILE + 1).read_to_end(&mut bytes).map_err(|e| e.to_string())?;
    if bytes.len() as u64 > LARGEST_FILE {
        return Err(format!("it is longer than {SECONDS} seconds"));
    }
    Ok(bytes)
}

/// Copies a file that the user has chosen into the folder mic-trays, if it can be played. Returns its name there.
pub fn copy(from: &Path, folder: &Path) -> Result<String, String> {
    let bytes = read(from)?;
    Wav::parse(&bytes)?;
    mics::keep(folder, "sound", "wav", &bytes)
}

impl Wav {
    fn parse(bytes: &[u8]) -> Result<Self, String> {
        const DAMAGED: &str = "it is damaged";
        let mut rest = match bytes {
            [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'A', b'V', b'E', rest @ ..] => rest,
            _ => return Err("it is not a WAV file".into()),
        };
        let mut format = None;
        loop {
            let (head, after) = rest.split_at_checked(8).ok_or(DAMAGED)?;
            let size = u32::from_le_bytes([head[4], head[5], head[6], head[7]]) as usize;
            let (content, after) = after.split_at_checked(size).ok_or(DAMAGED)?;
            match &head[..4] {
                b"fmt " => format = Some(content),
                b"data" => return Self::new(format.ok_or(DAMAGED)?, content),
                _ => (),
            }
            // Each part begins at an even place.
            rest = after.get(size % 2..).ok_or(DAMAGED)?;
        }
    }

    fn new(format: &[u8], data: &[u8]) -> Result<Self, String> {
        let word = |at: usize| Some(u16::from_le_bytes([*format.get(at)?, *format.get(at + 1)?]));
        let words = || Some(([word(0)?, word(2)?, word(12)?, word(14)?], word(4)? as u32 | (word(6)? as u32) << 16));
        let ([mut tag, channels, frame, bits], rate) = words().ok_or("it is damaged")?;
        if tag == EXTENSIBLE && format.get(26..40) == Some(&GUID_END) {
            tag = word(24).unwrap_or(tag);
        }
        if !matches!((tag, bits), (PCM, 8 | 16 | 24 | 32) | (FLOAT, 32)) {
            return Err("only PCM with 8, 16, 24 or 32 bit and float with 32 bit can be played".into());
        }
        if !(1..=2).contains(&channels) {
            return Err("it is neither mono nor stereo".into());
        }
        if !(8000..=192_000).contains(&rate) {
            return Err("its sample rate is not between 8000 and 192000 Hz".into());
        }
        if frame != channels * bits / 8 || !data.len().is_multiple_of(frame as usize) {
            return Err("it is damaged".into());
        }
        if data.is_empty() {
            return Err("it is empty".into());
        }
        if data.len() as u64 > SECONDS * rate as u64 * frame as u64 {
            return Err(format!("it is longer than {SECONDS} seconds"));
        }
        Ok(Self { tag, channels, rate, bits, data: data.into() })
    }

    /// The built-in one: two notes, falling for muted and rising for live.
    fn tone(muted: bool) -> Self {
        const RATE: u32 = 48000;
        /// Of each note, in seconds.
        const LENGTH: f32 = 0.09;
        let notes = if muted { [659.3, 440.] } else { [440., 659.3] };
        let samples = notes.into_iter().flat_map(|note| {
            (0..(LENGTH * RATE as f32) as u32).flat_map(move |i| {
                let time = i as f32 / RATE as f32;
                // Without a click at the beginning and the end.
                let volume = (time / 0.005).min((LENGTH - time) / 0.04).min(1.) * 0.25;
                let sample = (time * note * std::f32::consts::TAU).sin() * volume;
                ((sample * i16::MAX as f32) as i16).to_le_bytes()
            })
        });
        Self { tag: PCM, channels: 1, rate: RATE, bits: 16, data: samples.collect() }
    }

    fn frame(&self) -> usize {
        (self.channels * self.bits / 8) as usize
    }

    fn format(&self) -> WAVEFORMATEX {
        let frame = self.frame() as u16;
        WAVEFORMATEX {
            wFormatTag: self.tag,
            nChannels: self.channels,
            nSamplesPerSec: self.rate,
            nAvgBytesPerSec: self.rate * frame as u32,
            nBlockAlign: frame,
            wBitsPerSample: self.bits,
            cbSize: 0,
        }
    }
}

/// Plays on a thread of its own, which begins with the first sound.
pub struct Windows {
    /// Where the files of the user are.
    folder: PathBuf,
    sender: OnceCell<Sender<Sound>>,
}

impl Windows {
    pub fn new(folder: PathBuf) -> Self {
        Self { folder, sender: OnceCell::new() }
    }
}

impl Sounds for Windows {
    fn play(&self, sound: Sound) {
        let sender = self.sender.get_or_init(|| {
            let (sender, received) = channel();
            let folder = self.folder.clone();
            let started = std::thread::Builder::new().name("sounds".into()).spawn(move || run(&folder, &received));
            if let Err(e) = started {
                log::error!("there are no sounds: {e}");
            }
            sender
        });
        // Without the thread there is nobody to hear it, which the log says already.
        _ = sender.send(sound);
    }
}

fn run(folder: &Path, sounds: &Receiver<Sound>) {
    // SAFETY: ended below, after everything that was made on this thread is gone.
    if let Err(e) = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.ok() {
        log::error!("there are no sounds: {e}");
        return;
    }
    // Those that play, and the last one, which stays open so that the application stays in Windows' volume mixer.
    let mut outputs: Vec<Output> = Vec::new();
    loop {
        let playing = outputs.iter().any(|output| output.playing);
        let wait = if playing { Duration::from_millis(20) } else { Duration::MAX };
        match sounds.recv_timeout(wait) {
            Ok(sound) => {
                outputs.retain(|output| output.sound.mics.iter().all(|mic| !sound.mics.contains(mic)));
                let names = sound.mics.clone();
                let word = if sound.muted { "muted" } else { "live" };
                match Output::open(sound, folder).and_then(|mut output| output.start().map(|()| output)) {
                    Ok(output) => {
                        names.iter().for_each(|mic| log::info!("mic tray {mic}: plays {word}"));
                        outputs.push(output);
                    }
                    Err(e) => names.iter().for_each(|mic| log::warn!("mic tray {mic}: no sound: {e}")),
                }
            }
            Err(RecvTimeoutError::Timeout) => (),
            Err(RecvTimeoutError::Disconnected) => break,
        }
        for output in outputs.iter_mut().filter(|output| output.playing) {
            if let Err(e) = output.feed() {
                log::warn!("mic tray {}: no sound: {e}", output.sound.mics[0]);
                output.playing = false;
            }
        }
        let mut after = outputs.len();
        outputs.retain(|output| {
            after -= 1;
            output.playing || after == 0
        });
    }
    drop(outputs);
    // SAFETY: as above.
    unsafe { CoUninitialize() };
}

/// Where one sound is played. Windows may put it elsewhere the next time, so each has its own.
struct Output {
    sound: Sound,
    wav: Wav,
    /// How much of it Windows has.
    given: usize,
    playing: bool,
    client: IAudioClient,
    render: IAudioRenderClient,
}

impl Output {
    fn open(sound: Sound, folder: &Path) -> windows::core::Result<Self> {
        let wav = sound.file.as_ref().and_then(|file| {
            let wav = read(&folder.join(file)).and_then(|bytes| Wav::parse(&bytes));
            wav.inspect_err(|e| log::warn!("{file}: the built-in sound is used: {e}")).ok()
        });
        let wav = wav.unwrap_or_else(|| Wav::tone(sound.muted));
        // SAFETY: Windows copies the format and the name.
        unsafe {
            let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let device = match &sound.output {
                // One that Windows' volume mixer has for this application.
                None => devices.GetDefaultAudioEndpoint(eRender, eConsole)?,
                // Fails below if it is not connected.
                Some(id) => devices.GetDevice(&HSTRING::from(id))?,
            };
            let client: IAudioClient = device.Activate(CLSCTX_ALL, None)?;
            let flags = AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
            // Room for 0.2 seconds, in units of 100 ns.
            client.Initialize(AUDCLNT_SHAREMODE_SHARED, flags, 2_000_000, 0, &wav.format(), None)?;
            let render = client.GetService()?;
            if let Ok(session) = client.GetService::<IAudioSessionControl>() {
                _ = session.SetDisplayName(&HSTRING::from(TITLE), std::ptr::null());
            }
            Ok(Self { sound, wav, given: 0, playing: false, client, render })
        }
    }

    fn start(&mut self) -> windows::core::Result<()> {
        self.playing = true;
        self.feed()?;
        // SAFETY: a call without memory.
        unsafe { self.client.Start() }
    }

    /// Call it often enough that Windows never runs out of it.
    fn feed(&mut self) -> windows::core::Result<()> {
        let frame = self.wav.frame();
        let left = (self.wav.data.len() - self.given) / frame;
        // SAFETY: Windows gives room for exactly `frames`, in the format of the file.
        unsafe {
            let waiting = self.client.GetCurrentPadding()?;
            if left == 0 && waiting == 0 {
                self.playing = false;
                return self.client.Stop();
            }
            let frames = left.min((self.client.GetBufferSize()? - waiting) as usize);
            if frames > 0 {
                let part = &self.wav.data[self.given..][..frames * frame];
                let room = self.render.GetBuffer(frames as u32)?;
                std::ptr::copy_nonoverlapping(part.as_ptr(), room, part.len());
                self.render.ReleaseBuffer(frames as u32, 0)?;
                self.given += part.len();
            }
        }
        Ok(())
    }
}

#[cfg(test)]
pub mod fake {
    use super::*;
    use std::cell::RefCell;

    /// Notes what would be played.
    #[derive(Default)]
    pub struct Fake(pub RefCell<Vec<Sound>>);

    impl Sounds for Fake {
        fn play(&self, sound: Sound) {
            self.0.borrow_mut().push(sound);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mics::tests::Folder;

    fn part(name: &[u8; 4], content: &[u8]) -> Vec<u8> {
        let mut part = [name.as_slice(), &(content.len() as u32).to_le_bytes(), content].concat();
        part.resize(part.len().next_multiple_of(2), 0);
        part
    }

    fn riff(parts: &[Vec<u8>]) -> Vec<u8> {
        let parts = [b"WAVE".as_slice(), &parts.concat()].concat();
        [b"RIFF".as_slice(), &(parts.len() as u32).to_le_bytes(), &parts].concat()
    }

    fn format(tag: u16, channels: u16, rate: u32, bits: u16) -> Vec<u8> {
        let frame = channels * bits / 8;
        let words = [[tag, channels], [rate as u16, (rate >> 16) as u16], [0, 0], [frame, bits]].concat();
        words.into_iter().flat_map(u16::to_le_bytes).collect()
    }

    fn extensible(tag: u16, channels: u16, bits: u16) -> Vec<u8> {
        let more = [22_u16, bits, 0, 0, tag].into_iter().flat_map(u16::to_le_bytes).collect();
        [format(EXTENSIBLE, channels, 48000, bits), more, GUID_END.into()].concat()
    }

    fn file(format: &[u8], frames: usize) -> Vec<u8> {
        let size = u16::from_le_bytes([format[12], format[13]]) as usize;
        riff(&[part(b"fmt ", format), part(b"data", &vec![1; size * frames])])
    }

    #[test]
    fn the_formats_of_the_contract_are_accepted() {
        for (tag, bits) in [(PCM, 8), (PCM, 16), (PCM, 24), (PCM, 32), (FLOAT, 32)] {
            for channels in [1, 2] {
                for rate in [8000, 44100, 192_000] {
                    let wav = Wav::parse(&file(&format(tag, channels, rate, bits), 7)).unwrap();
                    assert_eq!((wav.tag, wav.channels, wav.rate, wav.bits), (tag, channels, rate, bits));
                    assert_eq!(wav.data.len(), 7 * (channels * bits / 8) as usize);
                }
                assert_eq!(Wav::parse(&file(&extensible(tag, channels, bits), 7)).unwrap().tag, tag);
            }
        }
        // Other parts before and after the sound, one of them with an odd size.
        let (sound, other) = (part(b"data", &[1, 2, 3]), part(b"LIST", b"abc"));
        let parts = [other.clone(), part(b"fmt ", &format(PCM, 1, 8000, 8)), other.clone(), sound, other];
        assert_eq!(Wav::parse(&riff(&parts)).unwrap().data, [1, 2, 3]);
        // Exactly 60 seconds.
        assert!(Wav::parse(&file(&format(PCM, 1, 8000, 8), 480_000)).is_ok());
    }

    #[test]
    fn other_files_are_refused_with_a_reason() {
        let pcm = format(PCM, 2, 44100, 16);
        let whole = file(&pcm, 100);
        let with = |change: &dyn Fn(&mut Vec<u8>)| {
            let mut format = pcm.clone();
            change(&mut format);
            file(&format, 100)
        };
        for (what, bytes, reason) in [
            ("nothing", vec![], "it is not a WAV file"),
            ("text", b"Some text that is no sound at all".to_vec(), "it is not a WAV file"),
            ("MP3", [b"ID3".as_slice(), &[0; 100]].concat(), "it is not a WAV file"),
            ("compressed", file(&format(2, 2, 44100, 4), 100), "only PCM"),
            ("12 bit", file(&format(PCM, 2, 44100, 12), 100), "only PCM"),
            ("float with 64 bit", file(&format(FLOAT, 2, 44100, 64), 100), "only PCM"),
            ("another extensible one", file(&extensible(0x92, 2, 16), 100), "only PCM"),
            ("six channels", file(&format(PCM, 6, 44100, 16), 100), "it is neither"),
            ("no channels", with(&|format| format[2] = 0), "it is neither"),
            ("too slow", file(&format(PCM, 2, 7999, 16), 100), "its sample rate"),
            ("too fast", file(&format(PCM, 2, 192_001, 16), 100), "its sample rate"),
            ("empty", file(&pcm, 0), "it is empty"),
            ("too long", file(&format(PCM, 1, 8000, 8), 480_001), "it is longer than 60 seconds"),
            ("another frame size", with(&|format| format[12] = 8), "it is damaged"),
            (
                "no frame size",
                riff(&[part(b"fmt ", &[1, 0, 2, 0, 68, 172, 0, 0, 0, 0, 0, 0, 0, 0, 16, 0]), part(b"data", &[0; 8])]),
                "it is damaged",
            ),
            ("half a frame", riff(&[part(b"fmt ", &pcm), part(b"data", &[0; 6])]), "it is damaged"),
            ("sound before its format", riff(&[part(b"data", &[0; 8]), part(b"fmt ", &pcm)]), "it is damaged"),
            ("no sound", riff(&[part(b"fmt ", &pcm)]), "it is damaged"),
            ("short format", riff(&[part(b"fmt ", &pcm[..10]), part(b"data", &[0; 8])]), "it is damaged"),
        ] {
            let error = Wav::parse(&bytes).expect_err(what);
            assert!(error.starts_with(reason), "{what}: {error}");
        }
        // Cut off anywhere, and with any wrong size.
        for end in 0..whole.len() {
            assert!(Wav::parse(&whole[..end]).is_err(), "{end}");
        }
        for at in [16, 40] {
            for size in [1, 3, 15, 399, 401, 1 << 31, u32::MAX - 7, u32::MAX] {
                let mut bytes = whole.clone();
                bytes[at..at + 4].copy_from_slice(&u32::to_le_bytes(size));
                assert!(Wav::parse(&bytes).is_err(), "{size} at {at}");
            }
        }
    }

    #[test]
    fn a_chosen_sound_is_copied_as_it_is() {
        let folder = Folder::new("sounds-copied");
        // With other parts, which are not needed to play it, and an ending in capitals.
        let parts = [part(b"LIST", b"abc"), part(b"fmt ", &format(PCM, 1, 8000, 8)), part(b"data", &[1, 2, 3])];
        let sound = [riff(&parts), b"more".into()].concat();
        let (from, trays) = (folder.beside("Beep & more.WAV"), folder.mic_trays());
        std::fs::write(&from, &sound).unwrap();
        assert_eq!(copy(&from, &trays), Ok("sound-1.wav".into()));
        assert_eq!(std::fs::read(&from).unwrap(), sound, "the user's own stays");
        // The original is not needed any more, and a copy can be chosen too.
        std::fs::remove_file(&from).unwrap();
        assert_eq!(copy(&trays.join("sound-1.wav"), &trays), Ok("sound-2.wav".into()));
        let files = [1, 2].map(|number| (format!("sound-{number}.wav"), Some(sound.clone())));
        assert_eq!(folder.files(), files.into());
    }

    #[test]
    fn what_cannot_be_played_is_not_copied() {
        let folder = Folder::new("sounds-refused");
        let (from, trays) = (folder.beside("chosen.wav"), folder.mic_trays());
        let sound = file(&format(PCM, 2, 44100, 16), 100);
        for (what, bytes, reason) in [
            ("text", b"Some text that is no sound at all".as_slice(), "it is not a WAV file"),
            ("nothing", b"", "it is not a WAV file"),
            ("cut off", &sound[..300], "it is damaged"),
            ("too long", &file(&format(PCM, 1, 8000, 8), 480_001), "it is longer than 60 seconds"),
        ] {
            std::fs::write(&from, bytes).unwrap();
            assert_eq!(copy(&from, &trays), Err(reason.into()), "{what}");
        }
        for (what, from) in [("missing", folder.beside("gone.wav")), ("a folder", folder.beside(""))] {
            let reason = copy(&from, &trays).unwrap_err();
            assert!(reason.contains("os error"), "{what}: {reason}");
        }
        assert_eq!(folder.files(), [].into());
        // A good one, but no folder for it.
        std::fs::write(&from, &sound).unwrap();
        _ = std::fs::remove_dir(&trays);
        std::fs::write(&trays, b"of the user").unwrap();
        let reason = copy(&from, &trays).unwrap_err();
        assert!(reason.contains("os error"), "{reason}");
        assert_eq!(std::fs::read(&trays).unwrap(), b"of the user");
    }

    #[test]
    fn the_two_tones_differ_and_are_quiet() {
        let [muted, live] = [true, false].map(Wav::tone);
        assert_ne!(muted, live);
        for tone in [muted, live] {
            let samples: Vec<_> = tone.data.as_chunks().0.iter().map(|sample| i16::from_le_bytes(*sample)).collect();
            let loudest = samples.iter().map(|sample| sample.unsigned_abs()).max().unwrap();
            assert!((2000..=i16::MAX as u16 / 2).contains(&loudest), "{loudest}");
            // No click: it begins and ends with silence, and does not jump.
            assert!(samples[0].abs() < 50 && samples.last().unwrap().abs() < 50);
            assert!(samples.windows(2).all(|two| (two[0] - two[1]).abs() < 1000));
            // As a file it would be accepted.
            let data = part(b"data", &tone.data);
            let format = format(tone.tag, tone.channels, tone.rate, tone.bits);
            assert_eq!(Wav::parse(&riff(&[part(b"fmt ", &format), data])), Ok(tone));
        }
    }

    #[test]
    #[ignore = "opens the default output; plays nothing"]
    fn live_output_opens() {
        // SAFETY: this thread ends with the test.
        unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.ok().unwrap();
        for (file, output, opens) in [(None, None, true), (Some("gone.wav"), None, true), (None, Some("gone"), false)] {
            let (file, output) = (file.map(str::to_owned), output.map(str::to_owned));
            let sound = Sound { mics: vec![1], muted: true, file, output };
            let time = std::time::Instant::now();
            let opened = Output::open(sound, Path::new("C:/no folder"));
            println!("{:?} in {:?}", opened.as_ref().map(|_| ()).map_err(|e| e.message()), time.elapsed());
            assert_eq!(opened.is_ok(), opens);
        }
    }
}
