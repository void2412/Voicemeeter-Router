//! The log file. Format and size limit: contracts/settings-and-log.md.

use log::{Level, LevelFilter, Log, Metadata, Record};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use windows::Win32::Foundation::SYSTEMTIME;
use windows::Win32::System::SystemInformation::GetLocalTime;

const LIMIT: u64 = 1024 * 1024;

/// Sends everything logged from now on to `path`.
pub fn start(path: &Path) -> io::Result<()> {
    let log = LogFile::open(path, LIMIT)?;
    if log::set_boxed_logger(Box::new(Logger(Mutex::new(log)))).is_ok() {
        log::set_max_level(LevelFilter::Info);
    }
    Ok(())
}

struct Logger(Mutex<LogFile>);

impl Log for Logger {
    fn enabled(&self, metadata: &Metadata) -> bool {
        // Libraries only report problems; our own lines are the change log.
        metadata.target().starts_with(env!("CARGO_CRATE_NAME")) || metadata.level() <= Level::Warn
    }

    fn log(&self, record: &Record) {
        if self.enabled(record.metadata()) {
            let line = line(unsafe { GetLocalTime() }, record.level(), record.args());
            // Nowhere left to report a failing log, and the mixer must keep working.
            let _ = self.0.lock().unwrap_or_else(|e| e.into_inner()).write(&line);
        }
    }

    fn flush(&self) {}
}

fn line(t: SYSTEMTIME, level: Level, message: impl std::fmt::Display) -> String {
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}.{:03} {level} {message}\n",
        t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond, t.wMilliseconds
    )
}

struct LogFile {
    path: PathBuf,
    file: File,
    size: u64,
    limit: u64,
}

impl LogFile {
    fn open(path: &Path, limit: u64) -> io::Result<Self> {
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)?;
        }
        if fs::metadata(path).is_ok_and(|m| m.len() >= limit) {
            fs::rename(path, path.with_extension("old.log"))?;
        }
        let file = OpenOptions::new().create(true).append(true).open(path)?;
        let size = file.metadata()?.len();
        Ok(Self { path: path.to_owned(), file, size, limit })
    }

    fn write(&mut self, line: &str) -> io::Result<()> {
        if self.size >= self.limit {
            *self = Self::open(&self.path, self.limit)?;
        }
        self.file.write_all(line.as_bytes())?;
        self.size += line.len() as u64;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_has_the_documented_format() {
        let time = SYSTEMTIME {
            wYear: 2026,
            wMonth: 12,
            wDay: 29,
            wHour: 6,
            wMinute: 10,
            wSecond: 2,
            wMilliseconds: 120,
            ..Default::default()
        };
        assert_eq!(line(time, Level::Info, "Strip[0].A1: 0 → 1"), "2026-12-29 06:10:02.120 INFO Strip[0].A1: 0 → 1\n");
    }

    #[test]
    fn full_log_is_renewed_while_running_and_at_start() {
        let folder = std::env::temp_dir().join(format!("vmr-log-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        let (path, old) = (folder.join("a.log"), folder.join("a.old.log"));

        let mut log = LogFile::open(&path, 10).unwrap();
        log.write("first line\n").unwrap();
        assert!(!old.exists());
        log.write("second line\n").unwrap();
        assert_eq!(fs::read_to_string(&old).unwrap(), "first line\n");
        assert_eq!(fs::read_to_string(&path).unwrap(), "second line\n");
        drop(log);

        let mut log = LogFile::open(&path, 10).unwrap();
        log.write("third\n").unwrap();
        assert_eq!(fs::read_to_string(&old).unwrap(), "second line\n");
        assert_eq!(fs::read_to_string(&path).unwrap(), "third\n");
        fs::remove_dir_all(&folder).unwrap();
    }
}
