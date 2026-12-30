//! The effects of the Sound Fx page: their types and values, where they fit, and how Voicemeeter gets there without a
//! jump in loudness. Types, ranges and stages: data-model.md of spec 003. Knows no windows.

use crate::mixer::{Connection, Line, Mixer};
use crate::settings::{Return, Settings};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Voicemeeter's values by its own parameter names, without the strip or bus.
pub type Values = BTreeMap<String, f32>;

pub const BANDS: usize = 6;
/// Values are the same if they differ by less.
const SAME: f32 = 0.01;
/// A gradual change takes 0.3 seconds, in steps of 20 ms.
pub const STEPS: u32 = 15;

/// The buttons at the top of the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Effect,
    Equalizer,
    NoiseGate,
    NoiseRemover,
    Compressor,
    Limiter,
    VoiceChanger,
}

impl Group {
    pub const ALL: [Self; 7] = [
        Self::Effect,
        Self::Equalizer,
        Self::NoiseGate,
        Self::NoiseRemover,
        Self::Compressor,
        Self::Limiter,
        Self::VoiceChanger,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Self::Effect => "Effect",
            Self::Equalizer => "Equalizer",
            _ => self.types().next().unwrap().title(),
        }
    }

    pub fn explanation(self) -> &'static str {
        match self {
            Self::Effect => "Adds a room, echoes or a special sound, or takes the singing out of music.",
            Self::Equalizer => "Makes low, middle or high sounds louder or quieter.",
            _ => self.types().next().unwrap().explanation(),
        }
    }

    pub fn types(self) -> impl Iterator<Item = Type> {
        Type::ALL.into_iter().filter(move |kind| kind.group() == self)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Type {
    Reverb,
    Delay,
    Modulation,
    Colour,
    VocalRemover,
    Equalizer,
    Tone,
    NoiseGate,
    NoiseRemover,
    Compressor,
    Limiter,
    VoiceChanger,
}

impl Type {
    pub const ALL: [Self; 12] = [
        Self::Reverb,
        Self::Delay,
        Self::Modulation,
        Self::Colour,
        Self::VocalRemover,
        Self::Equalizer,
        Self::Tone,
        Self::NoiseGate,
        Self::NoiseRemover,
        Self::Compressor,
        Self::Limiter,
        Self::VoiceChanger,
    ];

    /// In the settings file.
    pub fn key(self) -> &'static str {
        match self {
            Self::Reverb => "reverb",
            Self::Delay => "delay",
            Self::Modulation => "modulation",
            Self::Colour => "colour",
            Self::VocalRemover => "vocal-remover",
            Self::Equalizer => "equalizer",
            Self::Tone => "tone",
            Self::NoiseGate => "noise-gate",
            Self::NoiseRemover => "noise-remover",
            Self::Compressor => "compressor",
            Self::Limiter => "limiter",
            Self::VoiceChanger => "voice-changer",
        }
    }

    pub fn find(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.key() == key)
    }

    pub fn group(self) -> Group {
        match self {
            Self::Reverb | Self::Delay | Self::Modulation | Self::Colour | Self::VocalRemover => Group::Effect,
            Self::Equalizer | Self::Tone => Group::Equalizer,
            Self::NoiseGate => Group::NoiseGate,
            Self::NoiseRemover => Group::NoiseRemover,
            Self::Compressor => Group::Compressor,
            Self::Limiter => Group::Limiter,
            Self::VoiceChanger => Group::VoiceChanger,
        }
    }

    /// Within its group.
    pub fn title(self) -> &'static str {
        match self {
            Self::Reverb => "Reverb",
            Self::Delay => "Delay",
            Self::Modulation => "Modulation",
            Self::Colour => "Colour",
            Self::VocalRemover => "Vocal Remover",
            Self::Equalizer => "6 bands",
            Self::Tone => "Bass, middle, treble",
            Self::NoiseGate => "Noise Gate",
            Self::NoiseRemover => "Noise Remover",
            Self::Compressor => "Compressor",
            Self::Limiter => "Limiter",
            Self::VoiceChanger => "Voice Changer",
        }
    }

    /// On its own.
    pub fn full_title(self) -> String {
        match self.group() {
            Group::Equalizer => format!("Equalizer: {}", self.title()),
            _ => self.title().into(),
        }
    }

    pub fn explanation(self) -> &'static str {
        match self {
            Self::Reverb => "Adds the echo of a room.",
            Self::Delay => "Adds repeating echoes.",
            Self::Modulation => "Makes the sound swirl or thicken.",
            Self::Colour => "Makes a voice warmer, brighter or thinner.",
            Self::VocalRemover => "Takes the singing out of music.",
            Self::Equalizer => "Makes chosen low, middle or high sounds louder or quieter.",
            Self::Tone => "A simple equalizer with three sliders.",
            Self::NoiseGate => "Silences the input while nobody is speaking.",
            Self::NoiseRemover => "Reduces steady noise such as fans, also while speaking.",
            Self::Compressor => "Makes quiet and loud speech closer in volume.",
            Self::Limiter => "Stops sound from going above a chosen level.",
            Self::VoiceChanger => "Makes a voice higher, lower or different in character.",
        }
    }

    /// What the user has to know to hear it.
    pub fn notes(self) -> &'static [&'static str] {
        match self {
            Self::Reverb => &["Sets only how much. The kind of room is shared by all strips and set in Voicemeeter."],
            Self::Delay => {
                &["Sets only how much. The echoes are shared by all strips and set in Voicemeeter.", DELAY_NOTE]
            }
            _ => &[],
        }
    }

    /// Where Voicemeeter has it. It answers for other places too, but nothing happens there.
    pub fn fits(self, line: Line) -> bool {
        match self {
            Self::VocalRemover => line == Line::Strip(6),
            Self::Tone => matches!(line, Line::Strip(5..)),
            Self::Equalizer => matches!(line, Line::Strip(0..5) | Line::Bus(_)),
            Self::Limiter => true,
            _ => matches!(line, Line::Strip(0..5)),
        }
    }

    /// The switch that all strips share, for reverb and delay.
    pub fn shared(self) -> Option<&'static str> {
        match self {
            Self::Reverb => Some(REVERB_ON),
            Self::Delay => Some(DELAY_ON),
            _ => None,
        }
    }

    /// Everything Voicemeeter has for it on this strip or bus. Buses only play reverb and delay.
    pub fn parameters(self, line: Line) -> Vec<String> {
        match (self, line) {
            (Self::Reverb, Line::Bus(_)) => return vec!["ReturnReverb".into()],
            (Self::Delay, Line::Bus(_)) => return vec!["ReturnDelay".into()],
            _ => (),
        }
        if self == Self::Equalizer {
            let cells = (0..eq_channels(line)).flat_map(|j| (0..BANDS).map(move |k| (j, k)));
            let cells = cells.flat_map(|(j, k)| CELL.map(|name| cell(j, k, name)));
            return std::iter::once(EQ_ON.to_owned()).chain(cells).collect();
        }
        let switch = match self {
            Self::Reverb => Some(REVERB_ON),
            Self::Delay => Some(DELAY_ON),
            Self::VoiceChanger => Some(PITCH_ON),
            _ => None,
        };
        let mut all: Vec<String> = switch.into_iter().map(str::to_owned).collect();
        for detailed in [false, true] {
            all.extend(fields(self, detailed).iter().map(|field| field.parameter.to_owned()));
        }
        all.sort();
        all.dedup();
        all
    }
}

pub const DELAY_NOTE: &str = "Silent while all echoes are off in Voicemeeter's own delay settings, or while its C5 \
                              compressor takes the place of the delay.";
const REVERB_ON: &str = "Fx.Reverb.On";
const DELAY_ON: &str = "Fx.Delay.On";
pub const PITCH_ON: &str = "Pitch.On";
const EQ_ON: &str = "EQ.on";
const CELL: [&str; 5] = ["on", "type", "f", "gain", "q"];

fn cell(channel: usize, band: usize, name: &str) -> String {
    format!("EQ.channel[{channel}].cell[{band}].{name}")
}

/// A hardware strip is stereo.
fn eq_channels(line: Line) -> usize {
    if matches!(line, Line::Strip(_)) { 2 } else { 8 }
}

/// The name with the strip or bus. The switches of reverb and delay belong to none.
pub fn parameter(line: Line, name: &str) -> String {
    if name.starts_with("Fx.") { name.into() } else { format!("{}.{name}", line.parameter()) }
}

/// The number of a shape is the one Voicemeeter uses. The keys are for the settings file.
pub const SHAPES: [(&str, &str); 7] = [
    ("bell", "Bell"),
    ("notch", "Notch"),
    ("band", "Band only"),
    ("high-cut", "High cut"),
    ("low-cut", "Low cut"),
    ("low-shelf", "Low shelf"),
    ("high-shelf", "High shelf"),
];
/// The same for the vocal remover.
pub const MODES: [(&str, &str); 5] = [
    ("off", "Off"),
    ("all", "All voices"),
    ("keep-some", "Keep some bass and treble"),
    ("keep-more", "Keep more bass and treble"),
    ("voice-range", "Everything in the range of voices"),
];

/// One value of an effect.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Field {
    /// In the settings file.
    pub key: &'static str,
    pub label: &'static str,
    pub explanation: &'static str,
    pub min: f32,
    pub max: f32,
    pub neutral: f32,
    pub step: f32,
    pub unit: &'static str,
    parameter: &'static str,
    /// The names of the values from 0, if it is not a number.
    pub choices: &'static [(&'static str, &'static str)],
}

const fn field(
    key: &'static str,
    label: &'static str,
    (min, max, neutral, step): (f32, f32, f32, f32),
    unit: &'static str,
    parameter: &'static str,
    explanation: &'static str,
) -> Field {
    Field { key, label, explanation, min, max, neutral, step, unit, parameter, choices: &[] }
}

const AMOUNT: (f32, f32, f32, f32) = (0., 10., 0., 0.1);
const TONE: (f32, f32, f32, f32) = (-12., 12., 0., 0.1);
const SWITCH: &[(&str, &str)] = &[("off", "Off"), ("on", "On")];

const REVERB: [Field; 1] = [field("amount", "Amount", AMOUNT, "", "Reverb", "How much of the room is added.")];
const DELAY: [Field; 1] = [field("amount", "Amount", AMOUNT, "", "Delay", "How loud the echoes are.")];
const MODULATION: [Field; 2] = [
    field(
        "x",
        "Left to right",
        (-0.5, 0.5, 0., 0.01),
        "",
        "fx_x",
        "Left feeds the sound back into itself, right does not.",
    ),
    field("y", "Bottom to top", (0., 1., 0., 0.01), "", "fx_y", "Thickening at the bottom, swirling at the top."),
];
const COLOUR: [Field; 2] = [
    field("x", "Left to right", (-0.5, 0.5, 0., 0.01), "", "Color_x", "Moves between low, middle and high sounds."),
    field("y", "Bottom to top", (0., 1., 0., 0.01), "", "Color_y", "Further up is stronger, with a tiny room on top."),
];
const VOCAL_REMOVER: [Field; 1] = [Field {
    choices: &MODES,
    ..field(
        "mode",
        "What to remove",
        (0., 4., 0., 1.),
        "",
        "Karaoke",
        "Try another one if too much or too little is left.",
    )
}];
const TONES: [Field; 3] = [
    field("bass", "Bass", TONE, "dB", "EQGain1", "Low sounds, such as drums."),
    field("middle", "Middle", TONE, "dB", "EQGain2", "Most of a voice."),
    field("treble", "Treble", TONE, "dB", "EQGain3", "High sounds, such as cymbals."),
];
const GATE: [Field; 1] =
    [field("amount", "Amount", AMOUNT, "", "Gate", "More silences louder noise, too much cuts off quiet words.")];
const GATE_DETAILS: [Field; 6] = [
    field(
        "threshold",
        "Threshold",
        (-60., -10., -60., 0.5),
        "dB",
        "Gate.Threshold",
        "Quieter sound than this is silenced.",
    ),
    field(
        "damping",
        "Damping",
        (-60., -10., -60., 0.5),
        "dB",
        "Gate.Damping",
        "How quiet it becomes. The lowest is silence.",
    ),
    field(
        "sidechain",
        "Listen at",
        (100., 4000., 100., 1.),
        "Hz",
        "Gate.BPSidechain",
        "Which height of sound opens the gate.",
    ),
    field("attack", "Attack", (0., 1000., 10., 1.), "ms", "Gate.Attack", "How long it takes to open."),
    field("hold", "Hold", (0., 5000., 200., 10.), "ms", "Gate.Hold", "How long it stays open at least."),
    field("release", "Release", (0., 5000., 1250., 10.), "ms", "Gate.Release", "How long it takes to close."),
];
const DENOISER: [Field; 1] = [field(
    "amount",
    "Amount",
    AMOUNT,
    "",
    "Denoiser",
    "More removes more noise, too much makes a voice sound hollow.",
)];
const COMPRESSOR: [Field; 1] =
    [field("amount", "Amount", AMOUNT, "", "Comp", "More evens out more and makes quiet speech much louder.")];
const COMPRESSOR_DETAILS: [Field; 8] = [
    field("gain_in", "Input gain", (-24., 24., 0., 0.5), "dB", "Comp.GainIn", "Louder or quieter before it works."),
    field(
        "ratio",
        "Ratio",
        (1., 8., 1., 0.1),
        ": 1",
        "Comp.Ratio",
        "How strongly loud sound is held back. 1 does nothing.",
    ),
    field(
        "threshold",
        "Threshold",
        (-40., -3., -40., 0.5),
        "dB",
        "Comp.Threshold",
        "Louder sound than this is held back.",
    ),
    field("attack", "Attack", (0., 200., 10., 1.), "ms", "Comp.Attack", "How long it takes to react to loud sound."),
    field("release", "Release", (0., 5000., 50., 10.), "ms", "Comp.Release", "How long it takes to let go again."),
    field("knee", "Knee", (0., 1., 0.5, 0.01), "", "Comp.Knee", "Higher starts more softly around the threshold."),
    field("gain_out", "Output gain", (-24., 24., 0., 0.5), "dB", "Comp.GainOut", "Louder or quieter afterwards."),
    Field {
        choices: SWITCH,
        ..field(
            "make_up",
            "Auto make-up",
            (0., 1., 1., 1.),
            "",
            "Comp.MakeUp",
            "Makes up for what was held back, so all gets louder.",
        )
    },
];
const LIMITER: [Field; 1] = [field(
    "level",
    "Level",
    (-40., 12., 12., 0.5),
    "dB",
    "Limit",
    "Nothing gets louder than this. The highest does nothing.",
)];
const VOICE: [Field; 5] = [
    field(
        "mix",
        "Mix",
        (-100., 100., 100., 1.),
        "%",
        "Pitch.DryWet",
        "-100 is only your own voice, 100 only the changed one.",
    ),
    field("pitch", "Pitch", (-12., 12., 0., 0.1), "semitones", "Pitch.PitchValue", "Lower or higher."),
    field(
        "low",
        "Low character",
        (-12., 12., 0., 0.1),
        "semitones",
        "Pitch.LoFormant",
        "The size of the voice in its low part.",
    ),
    field(
        "middle",
        "Middle character",
        (-12., 12., 0., 0.1),
        "semitones",
        "Pitch.MedFormant",
        "The same in its middle part.",
    ),
    field("high", "High character", (-12., 12., 0., 0.1), "semitones", "Pitch.HiFormant", "The same in its high part."),
];
/// Of one band; `parameter` is the one within its cell.
const BAND: [Field; 4] = [
    Field {
        choices: &SHAPES,
        ..field("shape", "Shape", (0., 6., 0., 1.), "", "type", "What the band does around its frequency.")
    },
    field("frequency", "Frequency", (20., 20000., 0., 1.), "Hz", "f", "Which sounds: 100 is low, 10000 high."),
    field("level", "Level", TONE, "dB", "gain", "Louder or quieter."),
    field("q", "Q", (1., 100., 3., 0.1), "", "q", "Higher changes fewer sounds around the frequency."),
];
const NEUTRAL_FREQUENCIES: [f32; BANDS] = [50., 200., 800., 2000., 8000., 12000.];

/// The values of a type, for `Equalizer` those of all bands one after the other. `detailed` has a meaning only for
/// `Compressor` and `NoiseGate`.
pub fn fields(kind: Type, detailed: bool) -> Vec<Field> {
    match kind {
        Type::Reverb => REVERB.to_vec(),
        Type::Delay => DELAY.to_vec(),
        Type::Modulation => MODULATION.to_vec(),
        Type::Colour => COLOUR.to_vec(),
        Type::VocalRemover => VOCAL_REMOVER.to_vec(),
        Type::Equalizer => NEUTRAL_FREQUENCIES
            .iter()
            .flat_map(|frequency| {
                let mut band = BAND;
                band[1].neutral = *frequency;
                band
            })
            .collect(),
        Type::Tone => TONES.to_vec(),
        Type::NoiseGate if detailed => GATE_DETAILS.to_vec(),
        Type::NoiseGate => GATE.to_vec(),
        Type::NoiseRemover => DENOISER.to_vec(),
        Type::Compressor if detailed => COMPRESSOR_DETAILS.to_vec(),
        Type::Compressor => COMPRESSOR.to_vec(),
        Type::Limiter => LIMITER.to_vec(),
        Type::VoiceChanger => VOICE.to_vec(),
    }
}

/// The sound of an item, without its name.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "toml::Table", into = "toml::Table")]
pub struct Effect {
    pub kind: Type,
    /// The details of a compressor or noise gate instead of the amount.
    pub detailed: bool,
    /// In the order of `fields`.
    pub values: Vec<f32>,
}

/// One band of an equalizer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Band {
    /// See `SHAPES`.
    pub shape: usize,
    pub frequency: f32,
    pub level: f32,
    pub q: f32,
}

impl Band {
    pub fn has_level(self) -> bool {
        matches!(self.shape, 0 | 5 | 6)
    }

    pub fn has_q(self) -> bool {
        self.shape <= 2
    }

    /// How much louder this frequency gets, in dB. Checked against Voicemeeter in research.md, section 2.
    // shortcut: calculated for 192 kHz; at 48 kHz Voicemeeter's curve bends a little more above 10 kHz
    pub fn response(self, at: f32) -> f32 {
        let (gain, frequency) = (10f64.powf(self.level as f64 / 40.), self.frequency as f64);
        let q = match self.shape {
            0 => self.q as f64 / 2. / 10f64.powf(self.level.abs() as f64 / 40.),
            1 | 2 => self.q as f64 / 2.,
            _ => std::f64::consts::FRAC_1_SQRT_2,
        };
        let turn = std::f64::consts::TAU / 192000.;
        let (sin, cos) = (turn * frequency).sin_cos();
        let alpha = sin / 2. / q;
        let (up, down) = (gain + 1., gain - 1.);
        let root = 2. * gain.sqrt() * alpha;
        // Robert Bristow-Johnson's Audio EQ Cookbook.
        let (b, a) = match self.shape {
            0 => ([1. + alpha * gain, -2. * cos, 1. - alpha * gain], [1. + alpha / gain, -2. * cos, 1. - alpha / gain]),
            1 => ([1., -2. * cos, 1.], [1. + alpha, -2. * cos, 1. - alpha]),
            2 => ([alpha, 0., -alpha], [1. + alpha, -2. * cos, 1. - alpha]),
            3 => ([(1. - cos) / 2., 1. - cos, (1. - cos) / 2.], [1. + alpha, -2. * cos, 1. - alpha]),
            4 => ([(1. + cos) / 2., -1. - cos, (1. + cos) / 2.], [1. + alpha, -2. * cos, 1. - alpha]),
            5 => (
                [gain * (up - down * cos + root), 2. * gain * (down - up * cos), gain * (up - down * cos - root)],
                [up + down * cos + root, -2. * (down + up * cos), up + down * cos - root],
            ),
            _ => (
                [gain * (up + down * cos + root), -2. * gain * (down + up * cos), gain * (up + down * cos - root)],
                [up - down * cos + root, 2. * (down - up * cos), up - down * cos - root],
            ),
        };
        let power = |c: [f64; 3]| {
            let (sin, cos) = (turn * at as f64).sin_cos();
            let (sin2, cos2) = (2. * turn * at as f64).sin_cos();
            (c[0] + c[1] * cos + c[2] * cos2).powi(2) + (c[1] * sin + c[2] * sin2).powi(2)
        };
        (10. * (power(b) / power(a)).max(1e-12).log10()) as f32
    }
}

impl Effect {
    /// Leaves the sound as it is.
    pub fn new(kind: Type) -> Self {
        Self { kind, detailed: false, values: fields(kind, false).iter().map(|field| field.neutral).collect() }
    }

    pub fn fields(&self) -> Vec<Field> {
        fields(self.kind, self.detailed)
    }

    pub fn band(&self, i: usize) -> Band {
        let [shape, frequency, level, q] = self.values[4 * i..4 * i + 4] else { unreachable!() };
        Band { shape: shape as usize, frequency, level, q }
    }

    /// Which band a value belongs to.
    pub fn band_of(&self, value: usize) -> usize {
        value / BAND.len()
    }

    /// The curve of all bands together.
    pub fn response(&self, at: f32) -> f32 {
        (0..BANDS).map(|i| self.band(i).response(at)).sum()
    }

    /// Whether it can be used on this strip or bus with its values.
    pub fn fits(&self, line: Line) -> bool {
        let low = self.kind == Type::Limiter && self.values[0] < limits("Bus", "Limit").0;
        self.kind.fits(line) && !(low && matches!(line, Line::Bus(_)))
    }

    /// Where it can be used, in Voicemeeter's words.
    pub fn places(&self) -> Vec<&'static str> {
        let all = [
            (Line::Strip(0), "Hardware In 1-5"),
            (Line::Strip(6), if self.kind.fits(Line::Strip(5)) { "Virtual In 1-3" } else { "Virtual In 2" }),
            (Line::Bus(0), "A1-A5"),
            (Line::Bus(5), "B1-B3"),
        ];
        all.into_iter().filter(|(line, _)| self.fits(*line)).map(|(_, place)| place).collect()
    }

    /// What its value means for the places, if that is not plain.
    pub fn place_note(&self) -> Option<&'static str> {
        match (self.kind, self.values[0]) {
            (Type::Limiter, ..-20.) => Some("Only for strips, because buses go no lower than -20 dB."),
            (Type::Limiter, 0.01..) => Some("Buses treat this as 0 dB."),
            _ => None,
        }
    }

    /// Changes between the amount and the details. The details start with what the amount does.
    pub fn set_detailed(&mut self, detailed: bool) {
        if self.detailed == detailed || fields(self.kind, true) == fields(self.kind, false) {
            return;
        }
        let details = detailed.then(|| details(self.kind, self.values[0]));
        *self =
            Self { detailed, values: fields(self.kind, detailed).iter().map(|field| field.neutral).collect(), ..*self };
        if let Some(details) = details {
            self.values = self.fields().iter().map(|field| details[field.parameter]).collect();
        }
    }

    /// Everything Voicemeeter must have for it on this strip or bus.
    pub fn wanted(&self, line: Line) -> Values {
        if self.kind == Type::Equalizer {
            let mut values = Values::from([(EQ_ON.into(), 1.)]);
            for (j, k) in (0..eq_channels(line)).flat_map(|j| (0..BANDS).map(move |k| (j, k))) {
                let band = self.band(k);
                let level = if band.has_level() { band.level } else { 0. };
                let q = if band.has_q() { band.q } else { BAND[3].neutral };
                for (name, value) in CELL.into_iter().zip([1., band.shape as f32, band.frequency, level, q]) {
                    values.insert(cell(j, k, name), value);
                }
            }
            return values;
        }
        let fields = self.fields();
        // A limiter that is being edited may be too low for a bus.
        let value = |(field, value): (&Field, &f32)| (field.parameter.into(), limit(line, field.parameter, *value));
        let mut values: Values = fields.iter().zip(&self.values).map(value).collect();
        match self.kind {
            Type::Reverb => values.insert(REVERB_ON.into(), 1.),
            Type::Delay => values.insert(DELAY_ON.into(), 1.),
            Type::VoiceChanger => values.insert(PITCH_ON.into(), 1.),
            _ => None,
        };
        if !self.detailed {
            values.extend(details(self.kind, self.values[0]));
        }
        values
    }
}

/// The details Voicemeeter sets when it gets an amount. Measured, see research.md, section 3.
pub fn details(kind: Type, amount: f32) -> Values {
    if !matches!(kind, Type::Compressor | Type::NoiseGate) {
        return Values::new();
    }
    let mut values: Values =
        fields(kind, true).iter().map(|field| (field.parameter.to_owned(), field.neutral)).collect();
    if amount > 0. {
        let changed: &[(&str, f32)] = match kind {
            Type::Compressor => &[("Comp.Ratio", 1. + 0.3 * amount)],
            _ => &[
                ("Gate.Threshold", -50. + 3. * amount),
                ("Gate.Hold", 200. - 10. * amount),
                ("Gate.Release", 1250. - 100. * amount),
            ],
        };
        values.extend(changed.iter().map(|(name, value)| ((*name).to_owned(), *value)));
    }
    values
}

/// What Voicemeeter itself allows. An equalizer set there by hand goes further than the items here.
fn limits(line: &str, name: &str) -> (f32, f32) {
    if name.starts_with("EQ.channel") {
        return match name.rsplit_once('.').map(|(_, name)| name) {
            Some("type") => (0., 6.),
            Some("f") => (10., 30000.),
            Some("gain") => (-36., 18.),
            Some("q") => (0.3, 100.),
            _ => (0., 1.),
        };
    }
    match name {
        "Limit" if line.starts_with("Bus") => (-20., 12.),
        "ReturnReverb" | "ReturnDelay" => (0., 10.),
        _ => {
            let all = Type::ALL.into_iter().flat_map(|kind| [fields(kind, false), fields(kind, true)].concat());
            all.into_iter().find(|field| field.parameter == name).map_or((0., 1.), |field| (field.min, field.max))
        }
    }
}

/// Every value of an effect passes through here before it is written.
pub fn limit(line: Line, name: &str, value: f32) -> f32 {
    let (min, max) = limits(&line.parameter(), name);
    value.clamp(min, max)
}

/// Whether Voicemeeter has all of these.
pub fn matches(reported: &Values, wanted: &Values) -> bool {
    wanted.iter().all(|(name, value)| reported.get(name).is_some_and(|reported| same(*reported, *value)))
}

fn same(a: f32, b: f32) -> bool {
    (a - b).abs() < SAME
}

/// Values that are written together. The next ones follow when Voicemeeter has confirmed them.
#[derive(Clone, Debug, PartialEq)]
pub struct Stage {
    pub values: Values,
    /// Whether the ones that `is_gradual` names take `STEPS` steps.
    pub gradual: bool,
}

/// Whether going there in one step could be too loud at once.
pub fn is_gradual(name: &str, from: f32, to: f32) -> bool {
    match name {
        // It makes up for what it holds back, so a small step can be loud.
        "Comp.Ratio" => !same(from, to),
        // Down protects, so at once.
        "Limit" => to - from > 6.,
        "Reverb" | "Delay" | "ReturnReverb" | "ReturnDelay" => (to - from).abs() > 1.,
        "Comp.GainIn" | "Comp.GainOut" | "Comp.Threshold" | "Gate.Threshold" | "Gate.Damping" => (to - from).abs() > 6.,
        _ => (name.ends_with(".gain") || name.starts_with("EQGain")) && (to - from).abs() > 6.,
    }
}

/// What to write next on the way from the values Voicemeeter has to those it shall have; `None` at the end.
/// It is asked again after each stage, so it also finds the way from a change that was interrupted.
pub fn next_stage(kind: Type, now: &Values, target: &Values) -> Option<Stage> {
    if matches(now, target) {
        return None;
    }
    let (is, shall) = (|name: &str| now[name], |name: &str| target.get(name).copied());
    let stage = |gradual, values: Values| Some(Stage { values, gradual });
    let one = |name: &str, value: f32| Values::from([(name.to_owned(), value)]);
    match kind {
        Type::Equalizer => {
            let is_on = |values: &Values| values[EQ_ON] != 0.;
            let levels = |values: &Values| -> Vec<(String, f32)> {
                let levels = values.iter().filter(|(name, _)| name.ends_with(".gain"));
                levels.map(|(name, value)| (name.clone(), *value)).collect()
            };
            match (is_on(now), is_on(target)) {
                (false, true) => {
                    let mut quiet = target.clone();
                    quiet.remove(EQ_ON);
                    quiet.extend(levels(target).into_iter().map(|(name, level)| (name, level.min(0.))));
                    if matches(now, &quiet) { stage(false, one(EQ_ON, 1.)) } else { stage(false, quiet) }
                }
                (true, false) => {
                    let mut flat: Values = levels(now).into_iter().map(|(name, _)| (name, 0.)).collect();
                    flat.retain(|name, _| !same(now[name], 0.));
                    if flat.is_empty() { stage(false, one(EQ_ON, 0.)) } else { stage(true, flat) }
                }
                (true, true) => {
                    let jumps = levels(now).into_iter().filter(|(name, level)| {
                        *level >= SAME && jumps(name.strip_suffix("gain").unwrap(), now, target)
                    });
                    let lowered: Values = jumps.map(|(name, _)| (name, 0.)).collect();
                    if lowered.is_empty() { stage(true, target.clone()) } else { stage(true, lowered) }
                }
                (false, false) => stage(false, target.clone()),
            }
        }
        Type::Compressor | Type::NoiseGate => {
            let amount = if kind == Type::Compressor { "Comp" } else { "Gate" };
            let mut wanted = target.clone();
            // Voicemeeter replaces the details when it gets an amount. So they are there first, and nothing is heard.
            if let Some(value) = wanted.remove(amount)
                && !same(is(amount), value)
            {
                wanted = details(kind, value);
                if matches(now, &wanted) {
                    return stage(false, one(amount, value));
                }
            }
            let make_up = "Comp.MakeUp";
            if wanted.get(make_up).is_some_and(|on| !same(*on, is(make_up))) {
                // It is a gain of its own, which is 0 dB only while the ratio is 1.
                return if same(is("Comp.Ratio"), 1.) {
                    stage(false, one(make_up, wanted[make_up]))
                } else {
                    stage(true, one("Comp.Ratio", 1.))
                };
            }
            stage(true, wanted)
        }
        Type::Reverb | Type::Delay if target.contains_key("Reverb") || target.contains_key("Delay") => {
            let (on, amount) = if kind == Type::Reverb { (REVERB_ON, "Reverb") } else { (DELAY_ON, "Delay") };
            match shall(on) {
                Some(1.) if is(on) == 0. => {
                    if same(is(amount), 0.) {
                        stage(false, one(on, 1.))
                    } else {
                        stage(false, one(amount, 0.))
                    }
                }
                Some(0.) if is(on) != 0. && same(is(amount), target[amount]) => stage(false, one(on, 0.)),
                _ => stage(true, one(amount, target[amount])),
            }
        }
        _ => stage(true, target.clone()),
    }
}

/// Whether an item is on in the place where it was switched on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Off,
    On,
    /// Voicemeeter has other values now. They are the user's, so they stay.
    Changed,
    /// Without Voicemeeter.
    Unknown,
}

pub const NOT_RUNNING: &str = "Voicemeeter is not running.";

pub fn state(settings: &Settings, mixer: &Mixer, line: Line, kind: Type) -> State {
    let effect = settings.used(line, kind).and_then(|name| settings.effect(name));
    let (Some(effect), false) = (effect, mixer.is_switching_off(line, kind)) else { return State::Off };
    if mixer.connection() != Connection::Connected {
        return State::Unknown;
    }
    let is_there = || mixer.effect(line, kind).is_some_and(|reported| matches(&reported, &effect.wanted(line)));
    if mixer.is_changing(line, kind) || is_there() { State::On } else { State::Changed }
}

fn title(settings: &Settings, name: &str, line: Line) -> String {
    format!("\"{name}\" for {}", settings.words.of(line))
}

/// Switches an item on. It replaces one of the same type.
pub fn switch_on(settings: &mut Settings, mixer: &mut Mixer, line: Line, name: &str) -> Result<(), String> {
    let Some(effect) = settings.effect(name).filter(|effect| effect.fits(line)).cloned() else {
        return Err(format!("\"{name}\" cannot be used there."));
    };
    if mixer.connection() != Connection::Connected {
        return Err(NOT_RUNNING.into());
    }
    let kind = effect.kind;
    // What the user had, not what another item has put there.
    let kept = state(settings, mixer, line, kind) != State::Changed;
    let before = settings.before(line, kind).filter(|_| kept).or_else(|| {
        let mut before = mixer.read_effect(line, kind)?;
        let other = settings.uses().find(|(other, one, _)| (*other, *one) != (line, kind) && *one == kind);
        if let (Some(on), Some((other, ..))) = (kind.shared(), other) {
            before.insert(on.into(), settings.before(other, kind)?[on]);
        }
        Some(before)
    });
    let before = before.ok_or("Voicemeeter does not tell what it has there.")?;
    let is_first = !settings.uses().any(|(_, one, _)| one == kind);
    // Saved first, so that it can always be brought back.
    settings.change(|s| s.set_use(line, kind, name, &before))?;
    log::info!("\"{name}\" on for {}", settings.words.of(line));
    if is_first {
        for (bus, choice) in settings.returns(kind) {
            set_bus(settings, mixer, kind, bus, choice.amount, None)?;
        }
    }
    mixer.change_effect(line, kind, effect.wanted(line), title(settings, name, line), false);
    // One that is just being switched off must not take the shared reverb with it.
    let leaving = settings.uses().filter(|(other, one, _)| *one == kind && mixer.is_switching_off(*other, kind));
    for (other, _, name) in leaving.map(|(other, kind, name)| (other, kind, name.to_owned())).collect::<Vec<_>>() {
        go_back(settings, mixer, other, kind, &name);
    }
    Ok(())
}

/// `before` is what the bus gets back later, `None` for what it has now.
fn set_bus(
    settings: &mut Settings,
    mixer: &mut Mixer,
    kind: Type,
    bus: usize,
    amount: f32,
    mut before: Option<f32>,
) -> Result<(), String> {
    let line = Line::Bus(bus);
    if mixer.is_changing(line, kind) {
        // It is halfway between two values. A choice that is not kept was "off", with nothing before it.
        let known = settings.returns(kind).into_iter().find(|(one, _)| *one == bus);
        before = before.or(Some(known.map_or(0., |(_, choice)| choice.before)));
    }
    let reported = mixer.read_effect(line, kind).and_then(|values| values.into_values().next());
    let before = before.or(reported).ok_or(NOT_RUNNING)?;
    let choice = (amount != 0. || before != 0.).then_some(Return { amount, before });
    settings.change(|s| s.set_return(kind, bus, choice))?;
    mixer.set_returns(kind, bus, amount);
    Ok(())
}

/// Decides how much of the shared reverb or delay a bus plays, from 0 to 10, as long as one is on. Without one it is
/// like turning the knob in Voicemeeter, so it stays.
pub fn choose_bus(
    settings: &mut Settings,
    mixer: &mut Mixer,
    kind: Type,
    bus: usize,
    amount: f32,
) -> Result<(), String> {
    let known = settings.returns(kind).into_iter().find(|(one, _)| *one == bus);
    if settings.uses().any(|(_, one, _)| one == kind) {
        return set_bus(settings, mixer, kind, bus, amount, known.map(|(_, choice)| choice.before));
    }
    if known.is_some() {
        settings.change(|s| s.set_return(kind, bus, None))?;
    }
    mixer.set_returns(kind, bus, amount);
    Ok(())
}

/// Whether a strip sends something to the shared reverb or delay, also one that was turned up in Voicemeeter.
pub fn is_sent(mixer: &Mixer, kind: Type) -> bool {
    let sends = |line| mixer.effect(line, kind).is_some_and(|values| values.values().all(|value| *value > 0.));
    Line::all().filter(|line| kind.fits(*line)).any(sends)
}

/// Gives the buses back what they had, once no reverb or delay is on. What was changed in Voicemeeter stays.
fn release_buses(settings: &mut Settings, mixer: &mut Mixer, kind: Type) -> Result<(), String> {
    if settings.uses().any(|(_, one, _)| one == kind) {
        return Ok(());
    }
    for (bus, choice) in settings.returns(kind) {
        let line = Line::Bus(bus);
        let is_there =
            || mixer.effect(line, kind).is_some_and(|values| values.values().all(|v| same(*v, choice.amount)));
        if mixer.is_changing(line, kind) || is_there() {
            mixer.set_returns(kind, bus, choice.before);
        } else {
            settings.change(|s| s.set_return(kind, bus, None))?;
        }
    }
    Ok(())
}

/// Gives Voicemeeter the values from before. The use ends when it has confirmed them, see `settle`.
fn go_back(settings: &Settings, mixer: &mut Mixer, line: Line, kind: Type, name: &str) {
    let Some(mut before) = settings.before(line, kind) else { return };
    let others =
        settings.uses().any(|(other, one, _)| one == kind && other != line && !mixer.is_switching_off(other, kind));
    if let Some(on) = kind.shared().filter(|_| others) {
        before.remove(on);
    }
    mixer.change_effect(line, kind, before, title(settings, name, line), true);
}

/// Values that were changed in Voicemeeter stay.
pub fn switch_off(settings: &mut Settings, mixer: &mut Mixer, line: Line, kind: Type) -> Result<(), String> {
    let Some(name) = settings.used(line, kind).map(str::to_owned) else { return Ok(()) };
    match state(settings, mixer, line, kind) {
        State::Off => return Ok(()),
        State::Unknown => return Err(NOT_RUNNING.into()),
        State::On => go_back(settings, mixer, line, kind, &name),
        State::Changed => {
            settings.change(|s| s.remove_use(line, kind))?;
            release_buses(settings, mixer, kind)?;
        }
    }
    log::info!("\"{name}\" off for {}", settings.words.of(line));
    Ok(())
}

/// Replaces what was changed in Voicemeeter.
pub fn set_again(settings: &Settings, mixer: &mut Mixer, line: Line, kind: Type) -> Result<(), String> {
    let effect = settings.used(line, kind).and_then(|name| Some((name, settings.effect(name)?)));
    let Some((name, effect)) = effect else { return Ok(()) };
    if mixer.connection() != Connection::Connected {
        return Err(NOT_RUNNING.into());
    }
    log::info!("\"{name}\" set again for {}", settings.words.of(line));
    mixer.change_effect(line, kind, effect.wanted(line), title(settings, name, line), false);
    Ok(())
}

/// Lets the user hear unsaved values wherever the item is on; `None` brings the saved ones back.
pub fn edit(settings: &mut Settings, mixer: &mut Mixer, name: &str, draft: Option<Effect>) {
    let Some(kind) = settings.effects.get(name).map(|effect| effect.kind) else { return };
    let mut places = settings.places(name);
    places.retain(|line| state(settings, mixer, *line, kind) == State::On);
    settings.draft = draft.map(|effect| (name.to_owned(), effect));
    let effect = settings.effect(name).unwrap();
    for line in places {
        mixer.change_effect(line, kind, effect.wanted(line), title(settings, name, line), false);
    }
}

/// Switches an item off in these places before it is changed or deleted. `false` while that is not finished.
fn leave(settings: &mut Settings, mixer: &mut Mixer, name: &str, places: Vec<Line>) -> Result<bool, String> {
    let Some(kind) = settings.effects.get(name).map(|effect| effect.kind) else { return Ok(true) };
    if !places.is_empty() && mixer.connection() != Connection::Connected {
        return Err(format!("\"{name}\" must be switched off first, and Voicemeeter is not running."));
    }
    for line in &places {
        switch_off(settings, mixer, *line, kind)?;
    }
    Ok(places.iter().all(|line| settings.used(*line, kind) != Some(name)))
}

/// Where an item is on but cannot be used with these values.
pub fn unfit(settings: &Settings, name: &str, effect: &Effect) -> Vec<Line> {
    settings.places(name).into_iter().filter(|line| !effect.fits(*line)).collect()
}

/// Stores an item. `false` if it must be switched off somewhere first: then call it again after that.
pub fn save(settings: &mut Settings, mixer: &mut Mixer, name: &str, effect: &Effect) -> Result<bool, String> {
    let places = unfit(settings, name, effect);
    if !leave(settings, mixer, name, places)? {
        return Ok(false);
    }
    settings.change(|s| {
        s.effects.insert(name.into(), effect.clone());
        s.draft = None;
    })?;
    Ok(true)
}

/// The same for deleting it.
pub fn delete(settings: &mut Settings, mixer: &mut Mixer, name: &str) -> Result<bool, String> {
    let places = settings.places(name);
    if !leave(settings, mixer, name, places)? {
        return Ok(false);
    }
    settings.change(|s| {
        let Some(Effect { kind, .. }) = s.effects.remove(name) else { return };
        if !s.effects.values().any(|other| other.kind == kind) {
            (0..8).for_each(|bus| s.set_return(kind, bus, None));
        }
    })?;
    Ok(true)
}

/// Forgets what Voicemeeter has confirmed to be switched off. Call it after each step of the mixer.
pub fn settle(settings: &mut Settings, mixer: &mut Mixer) -> Result<bool, String> {
    let released = mixer.take_released();
    if released.is_empty() {
        return Ok(false);
    }
    settings.change(|s| released.iter().for_each(|(line, kind)| s.remove_use(*line, *kind)))?;
    for (_, kind) in released {
        release_buses(settings, mixer, kind)?;
    }
    Ok(true)
}

/// Everything the mixer must read to know what is on.
pub fn places(settings: &Settings) -> BTreeSet<(Line, Type)> {
    let mut places: BTreeSet<_> = settings.uses().map(|(line, kind, _)| (line, kind)).collect();
    // The windows of buses show how much they play of these, and whether a strip sends anything.
    for kind in [Type::Reverb, Type::Delay] {
        let shown = Line::all().filter(|line| kind.fits(*line) || matches!(line, Line::Bus(_)));
        places.extend(shown.map(|line| (line, kind)));
    }
    places
}

/// Whether a band goes to another place at once, where it could make something else louder.
fn jumps(band: &str, now: &Values, target: &Values) -> bool {
    let of = |values: &Values, name: &str| values[&format!("{band}{name}")];
    let far = |name: &str| {
        let ratio = of(target, name) / of(now, name);
        !(1. / 1.25..=1.25).contains(&ratio)
    };
    !same(of(now, "type"), of(target, "type")) || far("f") || far("q")
}

/// The same values for the settings file: equalizers mostly have equal channels, so only the first one is kept.
pub fn compact(values: &Values) -> Values {
    let first = |name: &str| {
        let (_, rest) = name.strip_prefix("EQ.channel[")?.split_once(']')?;
        Some(format!("EQ.channel[0]{rest}"))
    };
    let (mut kept, mut channels) = (Values::new(), BTreeMap::<String, Values>::new());
    for (name, value) in values {
        match name.strip_prefix("EQ.channel[").and_then(|rest| rest.split_once(']')) {
            Some((channel, _)) => _ = channels.entry(channel.into()).or_default().insert(name.clone(), *value),
            None => _ = kept.insert(name.clone(), *value),
        }
    }
    for (channel, own) in channels {
        if channel == "0" || own.iter().any(|(name, value)| values.get(&first(name).unwrap()) != Some(value)) {
            kept.extend(own);
        }
    }
    kept
}

/// The opposite of `compact`. The error names what is missing or unknown.
pub fn expand(kind: Type, line: Line, kept: &Values) -> Result<Values, String> {
    let mut values = Values::new();
    let parameters = kind.parameters(line);
    if let Some(unknown) = kept.keys().find(|name| !parameters.contains(name)) {
        return Err(format!("{unknown:?} is not known there"));
    }
    for name in parameters {
        let first = name.strip_prefix("EQ.channel[").and_then(|rest| rest.split_once(']'));
        let first = first.map(|(_, rest)| format!("EQ.channel[0]{rest}"));
        let value = kept.get(&name).or_else(|| kept.get(&first?)).ok_or_else(|| format!("{name:?} is missing"))?;
        if !value.is_finite() {
            return Err(format!("{name:?} is not a number"));
        }
        values.insert(name, *value);
    }
    Ok(values)
}

impl From<Effect> for toml::Table {
    fn from(effect: Effect) -> Self {
        let entry = |field: &Field, value: f32| {
            let value = match field.choices {
                [] => toml::Value::Float(value.to_string().parse().unwrap()),
                SWITCH => toml::Value::Boolean(value != 0.),
                choices => toml::Value::String(choices[value as usize].0.into()),
            };
            (field.key.to_owned(), value)
        };
        let fields = effect.fields();
        let mut entries = fields.iter().zip(&effect.values).map(|(field, value)| entry(field, *value));
        let mut table = Self::from_iter([("kind".into(), effect.kind.key().into())]);
        if effect.kind == Type::Equalizer {
            let bands = (0..BANDS).map(|_| toml::Value::Table(entries.by_ref().take(BAND.len()).collect()));
            table.insert("bands".into(), toml::Value::Array(bands.collect()));
        } else {
            table.extend(entries);
        }
        table
    }
}

/// Takes the values out of `table`, which must have nothing else.
fn read(mut table: toml::Table, fields: &[Field]) -> Result<Vec<f32>, String> {
    let value = |field: &Field| {
        let key = field.key;
        let value = table.remove(key).ok_or_else(|| format!("{key} is missing"))?;
        let number = match (&value, field.choices) {
            (toml::Value::Float(number), []) => Some(*number as f32),
            (toml::Value::Integer(number), []) => Some(*number as f32),
            (toml::Value::Boolean(on), SWITCH) => Some(*on as u8 as f32),
            (toml::Value::String(name), choices) if !choices.is_empty() && choices != SWITCH => {
                choices.iter().position(|(key, _)| key == name).map(|i| i as f32)
            }
            _ => None,
        };
        match number {
            Some(number) if (field.min..=field.max).contains(&number) => Ok(number),
            _ if field.choices.is_empty() => {
                Err(format!("{key}: {value} is not between {} and {}", field.min, field.max))
            }
            _ => Err(format!("{key}: {value} is not possible")),
        }
    };
    let values = fields.iter().map(value).collect::<Result<_, _>>()?;
    match table.keys().next() {
        Some(key) => Err(format!("{key} does not belong there")),
        None => Ok(values),
    }
}

impl TryFrom<toml::Table> for Effect {
    type Error = String;

    fn try_from(mut table: toml::Table) -> Result<Self, String> {
        let kind = table.remove("kind").ok_or("kind is missing")?;
        let kind = kind.as_str().and_then(Type::find).ok_or_else(|| format!("kind: {kind} is not possible"))?;
        if kind == Type::Equalizer {
            let bands = match table.remove("bands") {
                Some(toml::Value::Array(bands)) if bands.len() == BANDS => bands,
                _ => return Err(format!("bands: there must be {BANDS}")),
            };
            if let Some(key) = table.keys().next() {
                return Err(format!("{key} does not belong there"));
            }
            let bands = bands.into_iter().enumerate().map(|(i, band)| match band {
                toml::Value::Table(band) => read(band, &BAND).map_err(|e| format!("band {}: {e}", i + 1)),
                other => Err(format!("band {}: {other} is not possible", i + 1)),
            });
            let values = bands.collect::<Result<Vec<_>, _>>()?.concat();
            return Ok(Self { kind, detailed: false, values });
        }
        let has_details = matches!(kind, Type::Compressor | Type::NoiseGate) && !table.contains_key("amount");
        let values = read(table, &fields(kind, has_details))?;
        Ok(Self { kind, detailed: has_details, values })
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::remote::fake::Fake;
    use crate::remote::{self, Code, Dll, Output, Remote};
    use std::collections::HashMap;
    use std::path::PathBuf;
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    /// An effect of each type that changes something, and the ones with details.
    pub fn examples() -> Vec<Effect> {
        let mut all: Vec<_> = Type::ALL.into_iter().map(Effect::new).collect();
        for effect in &mut all {
            match effect.kind {
                Type::VocalRemover => effect.values = vec![2.],
                Type::Equalizer => {
                    effect.values[..8].copy_from_slice(&[4., 80., 0., 3., 0., 3000., 12., 1.5]);
                    effect.values[20..].copy_from_slice(&[6., 9000., -9., 3.]);
                }
                Type::Tone => effect.values = vec![12., -3., 7.5],
                Type::Limiter => effect.values = vec![-12.],
                Type::VoiceChanger => effect.values = vec![80., -4., 1., 2., 3.],
                Type::Modulation | Type::Colour => effect.values = vec![-0.25, 0.7],
                _ => effect.values = vec![7.3],
            }
        }
        for kind in [Type::NoiseGate, Type::Compressor] {
            let mut effect = Effect::new(kind);
            effect.set_detailed(true);
            for (value, field) in effect.values.iter_mut().zip(fields(kind, true)) {
                *value = if field.choices.is_empty() { (field.min + field.max) / 2. } else { 0. };
            }
            all.push(effect);
        }
        all
    }

    /// What Voicemeeter has before anything is changed.
    pub fn neutral(kind: Type, line: Line) -> Values {
        let mut values = Values::new();
        for name in kind.parameters(line) {
            let all = [fields(kind, false), fields(kind, true)].concat();
            let value = match kind {
                Type::Equalizer => Effect::new(kind).wanted(line)[&name],
                _ => all.iter().find(|field| field.parameter == name).map_or(0., |field| field.neutral),
            };
            values.insert(name, value);
        }
        if kind == Type::Equalizer {
            values.insert(EQ_ON.into(), 0.);
        }
        values
    }

    #[test]
    fn every_type_has_a_place_and_starts_neutral() {
        let count = |kind: Type| Line::all().filter(|line| kind.fits(*line)).count();
        let expected = [5, 5, 5, 5, 1, 13, 3, 5, 5, 5, 16, 5];
        assert_eq!(Type::ALL.map(count), expected);
        assert_eq!(Group::ALL.map(|group| group.types().count()), [5, 2, 1, 1, 1, 1, 1]);
        for kind in Type::ALL {
            assert_eq!(Type::find(kind.key()), Some(kind));
            assert!(!kind.explanation().is_empty());
            let line = Line::all().find(|line| kind.fits(*line)).unwrap();
            let mut wanted = Effect::new(kind).wanted(line);
            // Only what switches it on may differ.
            wanted.retain(|name, _| !name.to_lowercase().ends_with(".on") || name.contains("cell"));
            assert!(matches(&neutral(kind, line), &wanted), "{kind:?}");
        }
    }

    #[test]
    fn places_are_named_as_in_voicemeeter() {
        let places = |kind, value: Option<f32>| {
            let mut effect = Effect::new(kind);
            value.into_iter().for_each(|value| effect.values[0] = value);
            (effect.places(), effect.place_note().is_some())
        };
        assert_eq!(places(Type::VocalRemover, None), (vec!["Virtual In 2"], false));
        assert_eq!(places(Type::Tone, None), (vec!["Virtual In 1-3"], false));
        assert_eq!(places(Type::Equalizer, None), (vec!["Hardware In 1-5", "A1-A5", "B1-B3"], false));
        let everywhere = vec!["Hardware In 1-5", "Virtual In 1-3", "A1-A5", "B1-B3"];
        assert_eq!(places(Type::Limiter, Some(-20.)), (everywhere.clone(), false));
        assert_eq!(places(Type::Limiter, Some(3.)), (everywhere, true));
        assert_eq!(places(Type::Limiter, Some(-20.5)), (vec!["Hardware In 1-5", "Virtual In 1-3"], true));
    }

    #[test]
    fn the_parameters_are_those_of_the_contract() {
        let names = |kind: Type| kind.parameters(Line::Strip(0)).join(" ");
        assert_eq!(names(Type::Reverb), "Fx.Reverb.On Reverb");
        assert_eq!(names(Type::Delay), "Delay Fx.Delay.On");
        assert_eq!(names(Type::Modulation), "fx_x fx_y");
        assert_eq!(names(Type::Colour), "Color_x Color_y");
        assert_eq!(names(Type::VocalRemover), "Karaoke");
        assert_eq!(names(Type::Tone), "EQGain1 EQGain2 EQGain3");
        assert_eq!(names(Type::NoiseRemover), "Denoiser");
        assert_eq!(names(Type::Limiter), "Limit");
        assert_eq!(
            names(Type::NoiseGate),
            "Gate Gate.Attack Gate.BPSidechain Gate.Damping Gate.Hold Gate.Release Gate.Threshold"
        );
        assert_eq!(
            names(Type::Compressor),
            "Comp Comp.Attack Comp.GainIn Comp.GainOut Comp.Knee Comp.MakeUp Comp.Ratio Comp.Release Comp.Threshold"
        );
        assert_eq!(
            names(Type::VoiceChanger),
            "Pitch.DryWet Pitch.HiFormant Pitch.LoFormant Pitch.MedFormant Pitch.On Pitch.PitchValue"
        );
        assert_eq!(Type::Equalizer.parameters(Line::Strip(0)).len(), 61);
        assert_eq!(Type::Equalizer.parameters(Line::Bus(0)).len(), 241);
        assert_eq!(parameter(Line::Bus(1), &cell(7, 5, "gain")), "Bus[1].EQ.channel[7].cell[5].gain");
        assert_eq!(parameter(Line::Strip(1), REVERB_ON), "Fx.Reverb.On");
        // An effect never wants anything else.
        for effect in examples() {
            let line = Line::all().find(|line| effect.fits(*line)).unwrap();
            let known = effect.kind.parameters(line);
            assert!(effect.wanted(line).keys().all(|name| known.contains(name)), "{effect:?}");
        }
    }

    #[test]
    fn effects_are_read_as_they_were_written() {
        #[derive(Serialize, Deserialize, PartialEq, Debug)]
        struct File {
            effect: Effect,
        }
        for effect in examples() {
            let file = File { effect };
            let text = toml::to_string(&file).unwrap();
            assert_eq!(toml::from_str::<File>(&text).unwrap(), file, "{text}");
        }
        let bands = |shape: &str, count: usize| {
            let band = format!("{{ shape = \"{shape}\", frequency = 80, level = 0, q = 3 }}, ");
            format!("kind = \"equalizer\"\nbands = [{}]", band.repeat(count))
        };
        let read = |text: &str| toml::from_str::<Effect>(text).map_err(|e| e.to_string());
        assert!(read(&bands("low-cut", 6)).is_ok());
        for (wrong, named) in [
            ("amount = 3", "kind is missing"),
            ("kind = \"echo\"", "echo"),
            ("kind = \"limiter\"\nlevel = 12.5", "level: 12.5"),
            ("kind = \"limiter\"\nlevel = nan", "level: nan"),
            ("kind = \"limiter\"\nlevel = \"loud\"", "loud"),
            ("kind = \"limiter\"", "level is missing"),
            ("kind = \"limiter\"\nlevel = 1\namount = 1", "amount does not belong"),
            ("kind = \"noise-gate\"\namount = 3\nhold = 200", "hold does not belong"),
            ("kind = \"noise-gate\"\nhold = 200", "threshold is missing"),
            ("kind = \"vocal-remover\"\nmode = \"some\"", "some"),
            (&bands("low-cut", 5), "bands"),
            (&bands("triangle", 6), "band 1: shape: \"triangle\""),
        ] {
            let error = read(wrong).unwrap_err();
            assert!(error.contains(named), "{wrong}: {error}");
        }
    }

    #[test]
    fn equal_channels_are_kept_once() {
        let line = Line::Bus(2);
        let mut values = neutral(Type::Equalizer, line);
        assert_eq!(compact(&values).len(), 31);
        assert_eq!(expand(Type::Equalizer, line, &compact(&values)).unwrap(), values);
        values.insert(cell(5, 1, "gain"), -30.);
        assert_eq!(compact(&values).len(), 61);
        assert_eq!(expand(Type::Equalizer, line, &compact(&values)).unwrap(), values);
        let limiter = Values::from([("Limit".into(), 3.)]);
        assert_eq!(expand(Type::Limiter, line, &compact(&limiter)).unwrap(), limiter);
        assert!(expand(Type::Limiter, line, &Values::new()).unwrap_err().contains("Limit"));
        assert!(expand(Type::Tone, Line::Strip(5), &limiter).unwrap_err().contains("Limit"));
    }

    #[test]
    fn the_curve_is_the_one_measured_in_voicemeeter() {
        const AT: [f32; 7] = [100., 500., 840., 1000., 1190., 2000., 10000.];
        #[rustfmt::skip]
        let measured: [(usize, f32, &[f32], [f32; 7]); 10] = [
            (0, 12., &[1.], [2.0, 10.2, 11.9, 12.0, 11.9, 10.2, 2.0]),
            (0, 12., &[3.], [0.3, 5.4, 11.0, 12.0, 11.0, 5.4, 0.3]),
            (0, -12., &[3.], [-0.3, -5.4, -11.0, -12.0, -11.0, -5.4, -0.3]),
            (0, 12., &[10.], [0.0, 1.0, 6.7, 12.0, 6.7, 1.0, 0.0]),
            (1, 0., &[3.], [0.0, -0.8, -6.6, -67.8, -6.6, -0.8, 0.0]),
            (2, 0., &[3.], [-23.5, -7.8, -1.1, 0.0, -1.1, -7.8, -23.5]),
            (3, 0., &[1., 3.], [0.0, -0.3, -1.8, -3.0, -4.8, -12.3, -40.0]),
            (4, 0., &[1., 3.], [-39.8, -12.3, -4.8, -3.0, -1.8, -0.3, 0.0]),
            (5, 12., &[1., 3.], [12.0, 11.1, 7.8, 6.0, 4.2, 0.9, 0.0]),
            (6, 12., &[1., 3.], [0.0, 0.9, 4.2, 6.0, 7.8, 11.1, 12.0]),
        ];
        for (shape, level, qs, expected) in measured {
            for q in qs {
                let band = Band { shape, frequency: 1000., level, q: *q };
                for (at, expected) in AT.into_iter().zip(expected) {
                    let response = band.response(at);
                    let fine = if expected < -60. { response < -60. } else { (response - expected).abs() <= 0.3 };
                    assert!(fine, "{band:?} at {at} Hz: {response} instead of {expected}");
                }
            }
        }
        let mut effect = Effect::new(Type::Equalizer);
        assert!([20., 440., 20000.].into_iter().all(|at| effect.response(at).abs() < 0.001));
        // Two bands at the same place add up.
        effect.values[..8].copy_from_slice(&[0., 1000., 5., 3., 0., 1000., 4., 1.]);
        assert!((effect.response(1000.) - 9.).abs() < 0.01);
    }

    #[test]
    fn details_start_with_what_the_amount_does() {
        for (kind, amount, expected) in [
            (Type::Compressor, 7.3, vec![("Comp.Ratio", 3.19), ("Comp.Threshold", -40.), ("Comp.MakeUp", 1.)]),
            (Type::NoiseGate, 3., vec![("Gate.Threshold", -41.), ("Gate.Hold", 170.), ("Gate.Release", 950.)]),
            (Type::NoiseGate, 0., vec![("Gate.Threshold", -60.), ("Gate.Hold", 200.), ("Gate.Release", 1250.)]),
        ] {
            let mut effect = Effect::new(kind);
            effect.values = vec![amount];
            let before = effect.wanted(Line::Strip(0));
            effect.set_detailed(true);
            let after = effect.wanted(Line::Strip(0));
            assert!(matches(&before, &after), "{after:?}");
            for (name, value) in expected {
                assert!(same(after[name], value), "{name}: {}", after[name]);
            }
            assert_eq!(after.len(), fields(kind, true).len());
            effect.set_detailed(false);
            assert_eq!(effect, Effect::new(kind));
        }
        let mut limiter = Effect::new(Type::Limiter);
        limiter.set_detailed(true);
        assert_eq!(limiter, Effect::new(Type::Limiter));
    }

    /// Follows the stages as Voicemeeter would, and returns what each one wrote.
    fn walk(kind: Type, now: &mut Values, target: &Values) -> Vec<Stage> {
        let mut stages = Vec::new();
        while let Some(stage) = next_stage(kind, now, target) {
            for (name, value) in &stage.values {
                if matches!(name.as_str(), "Comp" | "Gate") {
                    now.extend(details(kind, *value));
                }
                now.insert(name.clone(), *value);
            }
            stages.push(stage);
            assert!(stages.len() < 10, "it never ends: {stages:?}");
        }
        assert!(matches(now, target));
        stages
    }

    fn names(stages: &[Stage]) -> Vec<Vec<&str>> {
        stages.iter().map(|stage| stage.values.keys().map(String::as_str).collect()).collect()
    }

    #[test]
    fn every_effect_gets_there_and_back() {
        for effect in examples() {
            for line in Line::all().filter(|line| effect.fits(*line)) {
                let before = neutral(effect.kind, line);
                let mut now = before.clone();
                walk(effect.kind, &mut now, &effect.wanted(line));
                walk(effect.kind, &mut now, &before);
            }
        }
    }

    #[test]
    fn an_equalizer_is_switched_on_and_off_without_boosts() {
        let line = Line::Strip(0);
        let mut effect = Effect::new(Type::Equalizer);
        effect.values[..8].copy_from_slice(&[0., 100., 12., 3., 0., 300., -12., 3.]);
        let gain = |values: &Values, band| values.get(&cell(1, band, "gain")).copied();
        // Something was set there before, but was off.
        let mut before = neutral(Type::Equalizer, line);
        before.insert(cell(1, 0, "gain"), 18.);
        let mut now = before.clone();
        let on = walk(Type::Equalizer, &mut now, &effect.wanted(line));
        assert_eq!((gain(&on[0].values, 0), gain(&on[0].values, 1)), (Some(0.), Some(-12.)));
        assert_eq!(names(&on[1..2]), [["EQ.on"]]);
        assert_eq!((on.len(), gain(&on[2].values, 0), on[2].gradual), (3, Some(12.), true));
        let off = walk(Type::Equalizer, &mut now, &before);
        assert_eq!((gain(&off[0].values, 0), gain(&off[0].values, 1), off[0].gradual), (Some(0.), Some(0.), true));
        assert_eq!(names(&off[1..2]), [["EQ.on"]]);
        assert_eq!((off.len(), off[2].gradual), (3, false));
    }

    #[test]
    fn a_boost_is_lowered_before_it_jumps() {
        let line = Line::Bus(0);
        let mut effect = Effect::new(Type::Equalizer);
        effect.values[..4].copy_from_slice(&[0., 100., 12., 3.]);
        let start = effect.wanted(line);
        for (change, expected) in [
            ([0., 5000., 12., 3.], 2),
            ([6., 100., 12., 3.], 2),
            ([0., 100., 12., 1.], 2),
            ([0., 110., 9., 3.], 1),
            ([0., 100., -12., 3.], 1),
        ] {
            effect.values[..4].copy_from_slice(&change);
            let stages = walk(Type::Equalizer, &mut start.clone(), &effect.wanted(line));
            assert_eq!(stages.len(), expected, "{change:?}");
            if expected == 2 {
                assert!(stages[0].values.iter().all(|(name, level)| name.ends_with("cell[0].gain") && *level == 0.));
            }
        }
        // A cut may jump: it makes nothing louder than it is without the effect.
        effect.values[..4].copy_from_slice(&[0., 100., -12., 3.]);
        let mut now = effect.wanted(line);
        effect.values[1] = 5000.;
        assert_eq!(walk(Type::Equalizer, &mut now, &effect.wanted(line)).len(), 1);
    }

    #[test]
    fn an_amount_is_written_when_its_details_are_there() {
        let line = Line::Strip(0);
        let before = neutral(Type::Compressor, line);
        let mut effect = Effect::new(Type::Compressor);
        effect.values = vec![10.];
        let mut now = before.clone();
        let on = walk(Type::Compressor, &mut now, &effect.wanted(line));
        assert_eq!((on.len(), on[0].gradual, names(&on[1..])), (2, true, vec![vec!["Comp"]]));
        // The amount is there already, but someone changed a detail: writing it again would do nothing.
        now.insert("Comp.Ratio".into(), 1.);
        let again = walk(Type::Compressor, &mut now, &effect.wanted(line));
        assert!(!names(&again).concat().contains(&"Comp"));

        // Back to an amount with other details, and without make-up.
        let mut own = before.clone();
        own.extend([("Comp".into(), 5.), ("Comp.Ratio".into(), 8.), ("Comp.MakeUp".into(), 0.)]);
        let back = walk(Type::Compressor, &mut now, &own);
        assert_eq!(names(&back)[1..], [vec!["Comp"], vec!["Comp.Ratio"], vec!["Comp.MakeUp"], names(&back)[4].clone()]);
        assert_eq!(back[2].values["Comp.Ratio"], 1.);
        assert!(back[2].gradual && back[4].gradual);

        // Details leave the amount alone.
        effect.set_detailed(true);
        effect.values[1] = 4.;
        let details = walk(Type::Compressor, &mut before.clone(), &effect.wanted(line));
        assert_eq!((details.len(), details[0].values.contains_key("Comp")), (1, false));
    }

    #[test]
    fn reverb_comes_and_goes_with_its_shared_switch() {
        let line = Line::Strip(3);
        let mut effect = Effect::new(Type::Reverb);
        effect.values = vec![4.];
        let mut now = Values::from([(REVERB_ON.into(), 0.), ("Reverb".into(), 9.)]);
        let before = now.clone();
        let on = walk(Type::Reverb, &mut now, &effect.wanted(line));
        assert_eq!(names(&on), [["Reverb"], ["Fx.Reverb.On"], ["Reverb"]]);
        assert_eq!((on[0].values["Reverb"], on[2].values["Reverb"]), (0., 4.));
        let off = walk(Type::Reverb, &mut now.clone(), &before);
        assert_eq!(names(&off), [["Reverb"], ["Fx.Reverb.On"]]);
        // Another strip still uses it.
        let stays = Values::from([("Reverb".into(), 0.)]);
        assert_eq!(names(&walk(Type::Reverb, &mut now, &stays)), [["Reverb"]]);
        assert_eq!(now[REVERB_ON], 1.);
    }

    #[test]
    fn only_what_could_be_loud_takes_time() {
        for (name, from, to, expected) in [
            ("Comp.Ratio", 1., 1.3, true),
            ("Comp.Ratio", 2., 2., false),
            ("Limit", -40., 12., true),
            ("Limit", 12., -40., false),
            ("Limit", 0., 6., false),
            ("Reverb", 0., 1., false),
            ("Delay", 0., 1.1, true),
            ("Comp", 0., 10., false),
            ("Denoiser", 10., 0., false),
            ("EQGain2", -12., 12., true),
            ("Comp.GainIn", 0., 6., false),
            ("Comp.GainOut", 0., 6.5, true),
            ("EQ.channel[0].cell[0].gain", 0., 7., true),
            ("EQ.channel[0].cell[0].f", 50., 5000., false),
            ("Gate.Hold", 0., 5000., false),
        ] {
            assert_eq!(is_gradual(name, from, to), expected, "{name} from {from} to {to}");
        }
    }

    #[test]
    fn values_stay_within_what_voicemeeter_allows() {
        for (line, name, expected) in [
            (Line::Strip(0), "Comp.GainIn", (-24., 24.)),
            (Line::Strip(5), "EQGain1", (-12., 12.)),
            (Line::Strip(0), "Limit", (-40., 12.)),
            (Line::Bus(0), "Limit", (-20., 12.)),
            (Line::Bus(0), "ReturnReverb", (0., 10.)),
            (Line::Bus(0), "EQ.channel[3].cell[2].gain", (-36., 18.)),
            (Line::Strip(0), "fx_x", (-0.5, 0.5)),
            (Line::Strip(0), "Gate.Release", (0., 5000.)),
            (Line::Strip(0), "Pitch.On", (0., 1.)),
            (Line::Strip(0), "EQ.on", (0., 1.)),
        ] {
            assert_eq!((limit(line, name, -99999.), limit(line, name, 99999.)), expected, "{name}");
        }
    }

    #[test]
    fn small_differences_do_not_count() {
        let wanted = Values::from([("Limit".into(), -6.)]);
        for (reported, expected) in [(-6., true), (-6.005, true), (-6.02, false)] {
            assert_eq!(matches(&Values::from([("Limit".into(), reported)]), &wanted), expected);
        }
        // An amount whose details were changed in Voicemeeter.
        let mut effect = Effect::new(Type::NoiseGate);
        effect.values = vec![3.];
        let mut reported = effect.wanted(Line::Strip(0));
        assert!(matches(&reported, &effect.wanted(Line::Strip(0))));
        reported.insert("Gate.Hold".into(), 500.);
        assert!(!matches(&reported, &effect.wanted(Line::Strip(0))));
    }

    struct Rig {
        fake: Arc<Fake>,
        mixer: Mixer,
        settings: Settings,
        path: PathBuf,
        now: Instant,
    }

    impl Drop for Rig {
        fn drop(&mut self) {
            _ = std::fs::remove_file(&self.path);
        }
    }

    impl Rig {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir().join(format!("vmr-fx-{name}-{}.toml", std::process::id()));
            _ = std::fs::remove_file(&path);
            let fake = Arc::new(Fake::potato());
            let settings = Settings::load(&path).unwrap();
            let mut rig = Self { mixer: Mixer::new(Ok(fake.clone())), fake, settings, path, now: Instant::now() };
            rig.steps(1);
            rig
        }

        /// As the application does it every 20 ms.
        fn steps(&mut self, count: usize) {
            for _ in 0..count {
                self.now += Duration::from_millis(20);
                self.fake.tick(20);
                self.mixer.watch(places(&self.settings));
                self.mixer.step(self.now);
                settle(&mut self.settings, &mut self.mixer).unwrap();
            }
        }

        /// Ends the application and starts it again.
        fn restart(&mut self) {
            self.settings = Settings::load(&self.path).unwrap();
            self.mixer = Mixer::new(Ok(self.fake.clone()));
            self.fake.state().dirty = true;
            self.steps(2);
        }

        fn add(&mut self, name: &str, effect: Effect) {
            assert_eq!(save(&mut self.settings, &mut self.mixer, name, &effect), Ok(true));
        }

        fn on(&mut self, line: Line, name: &str) {
            switch_on(&mut self.settings, &mut self.mixer, line, name).unwrap();
        }

        fn off(&mut self, line: Line, kind: Type) {
            switch_off(&mut self.settings, &mut self.mixer, line, kind).unwrap();
        }

        fn choose(&mut self, bus: usize, on: bool) {
            let amount = if on { 10. } else { 0. };
            choose_bus(&mut self.settings, &mut self.mixer, Type::Reverb, bus, amount).unwrap();
        }

        fn state(&self, line: Line, kind: Type) -> State {
            state(&self.settings, &self.mixer, line, kind)
        }

        fn edit(&mut self, name: &str, draft: Option<Effect>) {
            edit(&mut self.settings, &mut self.mixer, name, draft);
        }

        fn all(&self) -> HashMap<String, f32> {
            self.fake.state().numbers.clone()
        }

        fn limit(&self, line: Line) -> f32 {
            self.fake.number(&parameter(line, "Limit"))
        }
    }

    fn limiter(level: f32) -> Effect {
        Effect { values: vec![level], ..Effect::new(Type::Limiter) }
    }

    fn amount(kind: Type, amount: f32) -> Effect {
        Effect { values: vec![amount], ..Effect::new(kind) }
    }

    #[test]
    fn on_and_off_leaves_no_trace_for_every_type_and_place() {
        let mut rig = Rig::new("trace");
        // Something the user has set in each place.
        rig.fake.put("Strip[1].Comp", 4.);
        rig.fake.put("Strip[1].Comp.Ratio", 7.);
        rig.fake.put("Strip[1].Comp.MakeUp", 0.);
        rig.fake.put("Bus[2].EQ.channel[5].cell[3].gain", -30.);
        rig.fake.put("Bus[2].EQ.on", 1.);
        rig.fake.put("Strip[2].Pitch.On", 1.);
        rig.fake.put("Strip[4].Reverb", 3.);
        rig.steps(2);
        let before = rig.all();
        for (i, effect) in examples().into_iter().enumerate() {
            let (name, kind) = (format!("Effect {i}"), effect.kind);
            rig.add(&name, effect.clone());
            for line in Line::all().filter(|line| effect.fits(*line)) {
                rig.on(line, &name);
                rig.steps(80);
                assert_eq!(rig.state(line, kind), State::On, "{name} {line:?}");
                let now = rig.all();
                for (name, value) in effect.wanted(line) {
                    assert!(same(now[&parameter(line, &name)], value), "{kind:?} {line:?}: {name}");
                }
                let known: Vec<_> = kind.parameters(line).iter().map(|name| parameter(line, name)).collect();
                let others = now.iter().filter(|(name, value)| before[*name] != **value && !known.contains(name));
                assert_eq!(others.count(), 0, "{kind:?} {line:?} changed something else");

                // The values to bring back survive a restart.
                rig.fake.take_writes();
                rig.restart();
                assert_eq!((rig.state(line, kind), rig.fake.take_writes()), (State::On, vec![]));
                rig.off(line, kind);
                assert_eq!(rig.state(line, kind), State::Off);
                assert_eq!(rig.settings.used(line, kind), Some(name.as_str()), "forgotten too early");
                rig.steps(100);
                assert_eq!(rig.settings.used(line, kind), None);
                let now = rig.all();
                let differ: Vec<_> = now.iter().filter(|(name, value)| !same(before[*name], **value)).collect();
                assert!(differ.is_empty(), "{kind:?} {line:?}: {differ:?}");
            }
        }
        assert_eq!(rig.mixer.take_errors(), [""; 0]);
    }

    #[test]
    fn a_second_item_keeps_what_the_user_had() {
        let mut rig = Rig::new("second");
        let line = Line::Strip(0);
        rig.fake.put("Strip[0].Limit", 3.);
        rig.steps(2);
        rig.add("A", limiter(-10.));
        rig.add("B", limiter(-20.));
        rig.on(line, "A");
        rig.steps(5);
        rig.on(line, "B");
        rig.steps(5);
        assert_eq!((rig.settings.used(line, Type::Limiter), rig.limit(line)), (Some("B"), -20.));
        rig.off(line, Type::Limiter);
        // Switched on again before it was off.
        rig.steps(3);
        rig.on(line, "A");
        rig.steps(30);
        assert_eq!((rig.state(line, Type::Limiter), rig.limit(line)), (State::On, -10.));
        rig.off(line, Type::Limiter);
        rig.steps(30);
        assert_eq!((rig.state(line, Type::Limiter), rig.limit(line)), (State::Off, 3.));

        // Changed in Voicemeeter: now that is what the user has.
        rig.on(line, "A");
        rig.steps(5);
        rig.fake.put("Strip[0].Limit", -5.);
        rig.steps(1);
        assert_eq!(rig.state(line, Type::Limiter), State::Changed);
        rig.fake.take_writes();
        rig.on(line, "B");
        rig.steps(30);
        rig.off(line, Type::Limiter);
        rig.steps(30);
        assert_eq!(rig.limit(line), -5.);
    }

    #[test]
    fn what_was_changed_in_voicemeeter_stays() {
        let mut rig = Rig::new("changed");
        let line = Line::Bus(1);
        rig.add("A", limiter(-10.));
        rig.on(line, "A");
        rig.steps(5);
        rig.fake.put("Bus[1].Limit", -12.);
        rig.steps(1);
        rig.fake.take_writes();
        // The page writes nothing there, whatever happens to the item.
        rig.edit("A", Some(limiter(-3.)));
        rig.steps(5);
        rig.edit("A", None);
        rig.add("A", limiter(-4.));
        rig.steps(5);
        assert_eq!((rig.state(line, Type::Limiter), rig.fake.take_writes()), (State::Changed, vec![]));
        // Set again, with what is stored now.
        set_again(&rig.settings, &mut rig.mixer, line, Type::Limiter).unwrap();
        rig.steps(30);
        assert_eq!((rig.state(line, Type::Limiter), rig.limit(line)), (State::On, -4.));
        rig.fake.put("Bus[1].Limit", -12.);
        rig.steps(1);
        rig.fake.take_writes();
        rig.off(line, Type::Limiter);
        rig.steps(5);
        assert_eq!((rig.state(line, Type::Limiter), rig.settings.used(line, Type::Limiter)), (State::Off, None));
        assert_eq!(rig.fake.take_writes(), [""; 0]);
        // Deleting an item that was changed there writes nothing either.
        rig.on(line, "A");
        rig.steps(30);
        rig.fake.put("Bus[1].Limit", -1.);
        rig.steps(1);
        rig.fake.take_writes();
        assert_eq!(delete(&mut rig.settings, &mut rig.mixer, "A"), Ok(true));
        assert_eq!((rig.settings.effects.len(), rig.settings.uses().count()), (0, 0));
        rig.steps(5);
        assert_eq!(rig.fake.take_writes(), [""; 0]);
    }

    #[test]
    fn an_edit_is_heard_wherever_the_item_is_on() {
        let mut rig = Rig::new("edit");
        rig.add("A", limiter(-10.));
        let (strip, bus) = (Line::Strip(6), Line::Bus(0));
        rig.on(strip, "A");
        rig.on(bus, "A");
        rig.steps(5);
        rig.edit("A", Some(limiter(-14.)));
        assert_eq!(rig.state(bus, Type::Limiter), State::On);
        rig.steps(5);
        assert_eq!([rig.limit(strip), rig.limit(bus)], [-14.; 2]);
        // Too low for a bus, which stays at its lowest meanwhile.
        rig.edit("A", Some(limiter(-30.)));
        rig.steps(5);
        assert_eq!([rig.limit(strip), rig.limit(bus)], [-30., -20.]);
        assert_eq!(rig.state(bus, Type::Limiter), State::On);
        rig.edit("A", None);
        rig.steps(30);
        assert_eq!([rig.limit(strip), rig.limit(bus)], [-10.; 2]);
        // Saved with such a value, it is switched off there first.
        rig.edit("A", Some(limiter(-30.)));
        rig.steps(5);
        assert_eq!(unfit(&rig.settings, "A", &limiter(-30.)), [bus]);
        assert_eq!(save(&mut rig.settings, &mut rig.mixer, "A", &limiter(-30.)), Ok(false));
        assert_eq!(rig.settings.effects["A"], limiter(-10.));
        rig.steps(30);
        rig.add("A", limiter(-30.));
        assert_eq!([rig.limit(strip), rig.limit(bus)], [-30., 12.]);
        assert_eq!((rig.settings.places("A"), rig.state(strip, Type::Limiter)), (vec![strip], State::On));
        // Deleting switches it off first too.
        assert_eq!(delete(&mut rig.settings, &mut rig.mixer, "A"), Ok(false));
        rig.steps(30);
        assert_eq!(delete(&mut rig.settings, &mut rig.mixer, "A"), Ok(true));
        assert_eq!((rig.limit(strip), rig.settings.effects.len()), (12., 0));
        rig.restart();
    }

    #[test]
    fn nothing_is_written_without_voicemeeter_or_a_file() {
        let mut rig = Rig::new("offline");
        let line = Line::Bus(0);
        rig.add("A", limiter(-10.));
        rig.on(line, "A");
        rig.steps(5);
        rig.fake.state().online = false;
        rig.steps(2);
        assert_eq!(rig.state(line, Type::Limiter), State::Unknown);
        assert!(switch_on(&mut rig.settings, &mut rig.mixer, Line::Bus(1), "A").is_err());
        assert!(switch_off(&mut rig.settings, &mut rig.mixer, line, Type::Limiter).is_err());
        assert!(set_again(&rig.settings, &mut rig.mixer, line, Type::Limiter).is_err());
        assert!(delete(&mut rig.settings, &mut rig.mixer, "A").unwrap_err().contains("switched off first"));
        assert!(save(&mut rig.settings, &mut rig.mixer, "A", &limiter(-30.)).is_err());
        // What still fits can be saved. Then Voicemeeter has other values.
        rig.edit("A", Some(limiter(-6.)));
        rig.add("A", limiter(-6.));
        rig.fake.take_writes();
        rig.fake.state().online = true;
        rig.fake.state().dirty = true;
        rig.steps(5);
        assert_eq!((rig.state(line, Type::Limiter), rig.fake.take_writes()), (State::Changed, vec![]));

        // The old values must be in the file before anything is written.
        let folder = rig.path.with_extension("tmp");
        std::fs::create_dir(&folder).unwrap();
        assert!(switch_on(&mut rig.settings, &mut rig.mixer, Line::Bus(1), "A").is_err());
        rig.steps(5);
        std::fs::remove_dir(&folder).unwrap();
        assert_eq!((rig.state(Line::Bus(1), Type::Limiter), rig.fake.take_writes()), (State::Off, vec![]));
    }

    #[test]
    fn an_interrupted_way_back_can_be_finished() {
        let mut rig = Rig::new("interrupted");
        let line = Line::Strip(2);
        let mut effect = Effect::new(Type::Equalizer);
        effect.values[..4].copy_from_slice(&[0., 100., 12., 3.]);
        rig.add("A", effect);
        let before = rig.all();
        rig.on(line, "A");
        rig.steps(60);
        rig.off(line, Type::Equalizer);
        rig.steps(8);
        // The application ends in the middle.
        rig.restart();
        assert_eq!(rig.state(line, Type::Equalizer), State::Changed);
        set_again(&rig.settings, &mut rig.mixer, line, Type::Equalizer).unwrap();
        rig.steps(60);
        rig.off(line, Type::Equalizer);
        rig.steps(60);
        assert_eq!((rig.all(), rig.settings.used(line, Type::Equalizer)), (before, None));
    }

    #[test]
    fn a_refused_or_ignored_effect_gives_one_error() {
        for ignored in [false, true] {
            let mut rig = Rig::new(if ignored { "ignored" } else { "refused" });
            rig.add("A", examples()[5].clone());
            let names = [".cell[0].f", ".cell[1].f"].map(|end| format!("Strip[0].EQ.channel[0]{end}"));
            for name in names {
                let mut state = rig.fake.state();
                if ignored {
                    state.ignore.insert(name)
                } else {
                    state.refuse.insert(name)
                };
            }
            rig.on(Line::Strip(0), "A");
            rig.steps(100);
            let errors = rig.mixer.take_errors();
            assert_eq!(errors.len(), 1, "{errors:?}");
            assert!(errors[0].contains("\"A\" for Strip 1"), "{errors:?}");
            // What Voicemeeter really has is shown, and the old values are still there.
            assert_eq!(rig.state(Line::Strip(0), Type::Equalizer), State::Changed);
            assert!(rig.settings.before(Line::Strip(0), Type::Equalizer).is_some());
            assert_eq!(rig.fake.number("Strip[0].EQ.on"), 0., "heard with wrong values");
        }
    }

    #[test]
    fn an_effect_is_repeated_after_a_new_login() {
        let mut rig = Rig::new("login");
        rig.add("A", amount(Type::Compressor, 9.));
        rig.fake.state().deaf = true;
        rig.on(Line::Strip(0), "A");
        rig.steps(120);
        assert_eq!((rig.fake.state().reconnects, rig.mixer.take_errors()), (1, vec![]));
        assert_eq!((rig.fake.number("Strip[0].Comp"), rig.state(Line::Strip(0), Type::Compressor)), (9., State::On));
    }

    #[test]
    fn the_noise_remover_leaves_the_voice_changer_on() {
        let mut rig = Rig::new("voice");
        let line = Line::Strip(1);
        rig.add("Quiet", amount(Type::NoiseRemover, 5.));
        rig.add("Deep", examples()[11].clone());
        let voice = |rig: &Rig| rig.fake.number("Strip[1].Pitch.On");
        // Together, in both orders, and while the amount is moved.
        rig.on(line, "Quiet");
        rig.on(line, "Deep");
        rig.steps(10);
        for draft in [Some(6.), Some(7.), Some(2.), None] {
            rig.edit("Quiet", draft.map(|value| amount(Type::NoiseRemover, value)));
            rig.steps(1);
        }
        rig.steps(10);
        assert_eq!((voice(&rig), rig.fake.number("Strip[1].Denoiser")), (1., 5.));
        rig.off(line, Type::NoiseRemover);
        rig.steps(10);
        assert_eq!((voice(&rig), rig.state(line, Type::VoiceChanger)), (1., State::On));
        rig.on(line, "Quiet");
        rig.steps(10);
        rig.off(line, Type::VoiceChanger);
        rig.off(line, Type::NoiseRemover);
        rig.steps(10);
        assert_eq!((voice(&rig), rig.fake.number("Strip[1].Denoiser"), rig.settings.uses().count()), (0., 0., 0));
    }

    #[test]
    fn the_shared_reverb_stays_while_a_strip_uses_it() {
        for first in [0, 3] {
            let mut rig = Rig::new(&format!("shared-{first}"));
            rig.add("Hall", amount(Type::Reverb, 6.));
            let on = |rig: &Rig| rig.fake.number("Fx.Reverb.On");
            for strip in [0, 3] {
                rig.on(Line::Strip(strip), "Hall");
                rig.steps(30);
            }
            rig.off(Line::Strip(first), Type::Reverb);
            rig.steps(30);
            assert_eq!((on(&rig), rig.fake.number(&format!("Strip[{first}].Reverb"))), (1., 0.));
            rig.off(Line::Strip(3 - first), Type::Reverb);
            rig.steps(30);
            assert_eq!((on(&rig), rig.settings.uses().count()), (0., 0));

            // One comes while the other leaves.
            rig.on(Line::Strip(0), "Hall");
            rig.steps(30);
            rig.off(Line::Strip(0), Type::Reverb);
            rig.on(Line::Strip(3), "Hall");
            rig.steps(40);
            assert_eq!((on(&rig), rig.state(Line::Strip(3), Type::Reverb)), (1., State::On));
            // Both leave at once.
            rig.on(Line::Strip(0), "Hall");
            rig.steps(30);
            rig.off(Line::Strip(0), Type::Reverb);
            rig.off(Line::Strip(3), Type::Reverb);
            rig.steps(40);
            assert_eq!((on(&rig), rig.settings.uses().count()), (0., 0));
            assert_eq!(rig.mixer.take_errors(), [""; 0]);
        }
    }

    #[test]
    fn a_bus_plays_the_reverb_until_it_is_told_not_to() {
        let mut rig = Rig::new("returns");
        rig.fake.put("Bus[3].ReturnReverb", 4.);
        rig.add("Hall", amount(Type::Reverb, 6.));
        rig.on(Line::Strip(0), "Hall");
        rig.steps(30);
        let shown = |rig: &Rig| (0..8).filter(|bus| rig.mixer.returns(Type::Reverb, *bus) > 0.).collect::<Vec<_>>();
        // None is chosen automatically.
        assert_eq!(shown(&rig), [3]);
        rig.fake.take_writes();
        rig.choose(0, true);
        assert_eq!(shown(&rig), [0, 3]);
        rig.steps(30);
        rig.choose(3, false);
        rig.steps(30);
        assert_eq!(shown(&rig), [0]);
        let writes = rig.fake.take_writes();
        let (first, last) = (&writes[0], &writes[writes.len() - 1]);
        assert_eq!((writes.len(), last.as_str()), (2 * STEPS as usize, "Bus[3].ReturnReverb=0"));
        assert!(first.starts_with("Bus[0].ReturnReverb=0.6"), "{first}");
        let buses = |rig: &Rig| [0, 3].map(|bus| rig.fake.number(&format!("Bus[{bus}].ReturnReverb")));
        // Off and on again, faster than it fades.
        rig.fake.put("Bus[1].ReturnReverb", 0.);
        for on in [true, false, true] {
            rig.choose(1, on);
            rig.steps(5);
        }
        assert_eq!(rig.settings.returns(Type::Reverb)[1], (1, Return { amount: 10., before: 0. }));
        rig.choose(1, false);
        rig.steps(40);
        // Another strip still needs the choice.
        rig.on(Line::Strip(1), "Hall");
        rig.off(Line::Strip(0), Type::Reverb);
        rig.steps(40);
        assert_eq!(buses(&rig), [10., 0.]);
        // The last one takes it along, also after a restart, and the next one brings it back.
        rig.restart();
        rig.off(Line::Strip(1), Type::Reverb);
        rig.steps(60);
        assert_eq!(buses(&rig), [0., 4.]);
        rig.on(Line::Strip(0), "Hall");
        rig.steps(40);
        assert_eq!(buses(&rig), [10., 0.]);
        // Switched on again while the buses are on their way back.
        rig.off(Line::Strip(0), Type::Reverb);
        while buses(&rig)[0] == 10. {
            rig.steps(1);
        }
        rig.on(Line::Strip(0), "Hall");
        rig.steps(40);
        assert_eq!(buses(&rig), [10., 0.]);
        // What was changed in Voicemeeter stays, and so does the rest of the effect.
        rig.fake.put("Bus[0].ReturnReverb", 7.);
        rig.fake.put("Strip[0].Reverb", 2.);
        rig.steps(2);
        assert_eq!(rig.state(Line::Strip(0), Type::Reverb), State::Changed);
        rig.off(Line::Strip(0), Type::Reverb);
        rig.steps(40);
        assert_eq!(buses(&rig), [7., 4.]);
        // Without a reverb it is a knob: it stays, and the next reverb leaves it alone.
        choose_bus(&mut rig.settings, &mut rig.mixer, Type::Reverb, 3, 2.5).unwrap();
        rig.steps(40);
        rig.on(Line::Strip(0), "Hall");
        rig.steps(40);
        assert_eq!((buses(&rig), rig.settings.returns(Type::Reverb).len()), ([7., 2.5], 0));
        rig.off(Line::Strip(0), Type::Reverb);
        rig.steps(40);
        choose_bus(&mut rig.settings, &mut rig.mixer, Type::Reverb, 3, 4.).unwrap();
        rig.steps(40);
        // Deleting the last item switches it off and forgets the choice.
        rig.on(Line::Strip(0), "Hall");
        rig.choose(1, true);
        rig.steps(40);
        assert_eq!(rig.fake.number("Bus[1].ReturnReverb"), 10.);
        while !delete(&mut rig.settings, &mut rig.mixer, "Hall").unwrap() {
            rig.steps(1);
        }
        rig.steps(40);
        assert_eq!((rig.fake.number("Bus[1].ReturnReverb"), buses(&rig)), (0., [7., 4.]));
        assert!(rig.settings.returns(Type::Reverb).is_empty() && !rig.mixer.is_changing_effects());
        assert_eq!(rig.mixer.take_errors(), [""; 0]);
    }

    const STRIP: Line = Line::Strip(4);
    const BUS: Line = Line::Bus(7);
    const SENDS: [&str; 8] = ["A1", "A2", "A3", "A4", "A5", "B1", "B2", "B3"];

    /// The real Voicemeeter, but only the places of the test can be changed.
    struct Guarded {
        remote: Dll,
        before: HashMap<String, f32>,
        refused: Mutex<Vec<String>>,
    }

    impl Guarded {
        fn is_send(parameter: &str) -> bool {
            SENDS.iter().any(|bus| super::parameter(STRIP, bus) == parameter)
        }

        fn is_allowed(parameter: &str) -> bool {
            let places = [STRIP, BUS].into_iter();
            let mut places = places.flat_map(|line| Type::ALL.map(|kind| (line, kind))).filter(|(l, k)| k.fits(*l));
            let shared = [Type::Reverb, Type::Delay].map(|kind| kind.shared().unwrap());
            Self::is_send(parameter)
                || shared.contains(&parameter)
                || parameter == super::parameter(STRIP, PITCH_ON)
                || places.any(|(line, kind)| {
                    kind.parameters(line).iter().any(|name| super::parameter(line, name) == parameter)
                })
        }

        /// Every value of every type in every place, all volumes and all mutes.
        fn read(&self) -> HashMap<String, f32> {
            let mut names = Vec::new();
            for line in Line::all() {
                names.extend([super::parameter(line, "Gain"), super::parameter(line, "Mute")]);
                for kind in Type::ALL.into_iter().filter(|kind| kind.fits(line)) {
                    names.extend(kind.parameters(line).iter().map(|name| super::parameter(line, name)));
                }
            }
            names.extend(SENDS.map(|bus| super::parameter(STRIP, bus)));
            names.extend((0..64).map(|i| format!("Strip[{}].GainLayer[{}]", i / 8, i % 8)));
            _ = self.remote.dirty();
            names.into_iter().filter_map(|name| Some((name.clone(), self.remote.get(&name).ok()?))).collect()
        }

        fn differences(&self) -> Vec<(String, f32, f32)> {
            let now = self.read().into_iter();
            let now = now.filter_map(|(name, value)| Some((name.clone(), *self.before.get(&name)?, value)));
            now.filter(|(_, before, value)| !same(*before, *value)).collect()
        }

        /// The highest level of the strip or bus in 3 seconds.
        fn loudest(&self, stage: remote::Stage, channels: std::ops::Range<usize>) -> f32 {
            let read = || channels.clone().map(|i| self.remote.level(stage, i).unwrap()).fold(0., f32::max);
            // The first one is the maximum of the time before.
            read();
            let rounds = (0..60).map(|_| {
                std::thread::sleep(Duration::from_millis(50));
                read()
            });
            rounds.fold(0., f32::max)
        }
    }

    impl Guarded {
        /// The amounts come first, because they replace their details, and the sends last. Returns what still differs.
        fn restore(&self) -> Vec<(String, f32, f32)> {
            for _ in 0..8 {
                let mut differ = self.differences();
                differ.retain(|(name, ..)| Self::is_allowed(name));
                if differ.iter().any(|(name, ..)| !Self::is_send(name)) {
                    differ.retain(|(name, ..)| !Self::is_send(name));
                }
                differ.sort_by_key(|(name, ..)| (name.matches('.').count(), name.ends_with("On")));
                differ.iter().for_each(|(name, before, _)| _ = self.remote.set(name, *before));
                std::thread::sleep(Duration::from_millis(300));
            }
            self.differences()
        }
    }

    impl Drop for Guarded {
        /// Also after a failure.
        fn drop(&mut self) {
            println!("different at the end: {:?}", self.restore());
        }
    }

    impl Remote for Guarded {
        fn reconnect(&self) -> Result<(), Code> {
            self.remote.reconnect()
        }
        fn dirty(&self) -> Result<bool, Code> {
            self.remote.dirty()
        }
        fn edition(&self) -> Result<i32, Code> {
            self.remote.edition()
        }
        fn get(&self, parameter: &str) -> Result<f32, Code> {
            self.remote.get(parameter)
        }
        fn get_text(&self, parameter: &str) -> Result<String, Code> {
            self.remote.get_text(parameter)
        }
        fn set(&self, parameter: &str, value: f32) -> Result<(), Code> {
            if !Self::is_allowed(parameter) {
                self.refused.lock().unwrap().push(parameter.into());
                return Err(-1);
            }
            self.remote.set(parameter, value)
        }
        fn set_text(&self, parameter: &str, _: &str) -> Result<(), Code> {
            self.refused.lock().unwrap().push(parameter.into());
            Err(-1)
        }
        fn level(&self, stage: remote::Stage, channel: usize) -> Result<f32, Code> {
            self.remote.level(stage, channel)
        }
        fn outputs(&self) -> Vec<Output> {
            Vec::new()
        }
        fn inputs(&self) -> Vec<Output> {
            Vec::new()
        }
    }

    /// `cargo test real_voicemeeter_effects -- --ignored --nocapture`. Ask the user first, and restart the application
    /// afterwards. It stops if Hardware In 5 or B3 is in use, and brings everything back.
    #[test]
    #[ignore = "changes the effects of Hardware In 5 and B3 in the real Voicemeeter"]
    fn real_voicemeeter_effects() {
        let remote = Dll::connect().unwrap_or_else(|_| panic!("no Voicemeeter"));
        std::thread::sleep(Duration::from_millis(500));
        let mut real = Guarded { remote, before: HashMap::new(), refused: Mutex::default() };
        real.before = real.read();
        let get = |real: &Guarded, name: &str| real.remote.get(name).unwrap();
        assert_eq!(real.get_text("Strip[4].device.name").unwrap(), "", "Hardware In 5 has a device");
        let loudest = [real.loudest(remote::Stage::Input, 8..10), real.loudest(remote::Stage::Output, 56..64)];
        assert!(loudest.iter().all(|level| *level < 1e-5), "not silent: {loudest:?}");
        // With both, the shared effect of another strip would be heard.
        let is_shared_heard = [Type::Reverb, Type::Delay].map(|kind| {
            let any =
                |lines: Vec<Line>, name: &str| lines.iter().any(|line| get(&real, &super::parameter(*line, name)) > 0.);
            let name = if kind == Type::Reverb { "Reverb" } else { "Delay" };
            any((0..8).map(Line::Strip).filter(|line| *line != STRIP).collect(), name)
                && any((0..8).map(Line::Bus).collect(), &format!("Return{name}"))
        });
        let backup = std::env::temp_dir().join("vmr-voicemeeter-before-effects.xml");
        _ = std::fs::remove_file(&backup);
        real.remote.set_text("Command.Save", &backup.to_string_lossy()).unwrap();
        std::thread::sleep(Duration::from_secs(1));
        assert!(std::fs::metadata(&backup).is_ok_and(|file| file.len() > 1000), "Voicemeeter's settings are not saved");

        // Nothing of it can be heard anywhere, also if the strip gets a sound meanwhile.
        SENDS.iter().for_each(|bus| real.remote.set(&super::parameter(STRIP, bus), 0.).unwrap());
        std::thread::sleep(Duration::from_millis(300));
        let differences = |real: &Guarded| {
            let mut differ = real.differences();
            differ.retain(|(name, ..)| !Guarded::is_send(name));
            differ
        };
        let real = Arc::new(real);
        let path = std::env::temp_dir().join(format!("vmr-fx-real-{}.toml", std::process::id()));
        _ = std::fs::remove_file(&path);
        let mut settings = Settings::load(&path).unwrap();
        let mut mixer = Mixer::new(Ok(real.clone()));
        // Until nothing is being changed. Returns how many milliseconds it took.
        let run = |settings: &mut Settings, mixer: &mut Mixer| {
            let start = Instant::now();
            while start.elapsed() < Duration::from_secs(4) {
                mixer.watch(places(settings));
                mixer.step(Instant::now());
                settle(settings, mixer).unwrap();
                if !mixer.is_changing_effects() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            start.elapsed().as_millis()
        };
        run(&mut settings, &mut mixer);
        let mut failed = Vec::new();
        for (i, effect) in examples().into_iter().enumerate() {
            let (name, kind) = (format!("Effect {i}"), effect.kind);
            if (kind == Type::Reverb && is_shared_heard[0]) || (kind == Type::Delay && is_shared_heard[1]) {
                println!("{kind:?}: skipped, another strip would be heard");
                continue;
            }
            save(&mut settings, &mut mixer, &name, &effect).unwrap();
            for line in [STRIP, BUS].into_iter().filter(|line| effect.fits(*line)) {
                switch_on(&mut settings, &mut mixer, line, &name).unwrap();
                let on = run(&mut settings, &mut mixer);
                let now = real.read();
                let wrong = effect
                    .wanted(line)
                    .into_iter()
                    .filter(|(name, value)| !same(now[&super::parameter(line, name)], *value));
                let wrong: Vec<_> =
                    wrong.map(|(name, value)| (now[&super::parameter(line, &name)], name, value)).collect();
                let own: Vec<_> = kind.parameters(line).iter().map(|name| super::parameter(line, name)).collect();
                let mut others = differences(&real);
                others.retain(|(name, ..)| !own.contains(name));
                let is_on = state(&settings, &mixer, line, kind) == State::On;
                switch_off(&mut settings, &mut mixer, line, kind).unwrap();
                let off = run(&mut settings, &mut mixer);
                let left = differences(&real);
                println!("{kind:?} on {line:?}: on after {on} ms, off after {off} ms");
                if !is_on || !wrong.is_empty() || !others.is_empty() || !left.is_empty() {
                    failed.push(format!(
                        "{kind:?} {line:?}: on {is_on}, wrong {wrong:?}, others {others:?}, left {left:?}"
                    ));
                }
            }
        }
        failed.extend(mixer.take_errors());
        failed.extend(real.refused.lock().unwrap().iter().map(|name| format!("tried to change {name}")));

        // What an amount does to its details.
        let details = || {
            std::thread::sleep(Duration::from_millis(200));
            _ = real.dirty();
            let names = Type::Compressor.parameters(STRIP).into_iter().map(|name| super::parameter(STRIP, &name));
            names.map(|name| (name.clone(), get(&real, &name))).collect::<Vec<_>>()
        };
        real.set("Strip[4].Comp", 4.).unwrap();
        let four = details();
        real.set("Strip[4].Comp", 4.).unwrap();
        println!("the same amount again changes nothing: {}", details() == four);
        for (name, value) in [("GainIn", 3.), ("Attack", 50.), ("Knee", 0.9), ("GainOut", -3.)] {
            real.set(&format!("Strip[4].Comp.{name}"), value).unwrap();
        }
        println!("own details: {:?}", details());
        real.set("Strip[4].Comp", 4.).unwrap();
        println!("the same amount after own details: {:?}", details());
        real.set("Strip[4].Comp", 5.).unwrap();
        println!("another amount after own details: {:?}", details());

        failed.extend(real.restore().iter().map(|differ| format!("not restored: {differ:?}")));
        _ = std::fs::remove_file(&path);
        assert!(failed.is_empty(), "{}", failed.join("\n"));
    }
}
