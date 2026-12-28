//! Only one application may control Voicemeeter: a newly started one closes the one before it.

use std::time::Duration;
use windows::Win32::Foundation::{HANDLE, WAIT_ABANDONED, WAIT_OBJECT_0};
use windows::Win32::System::Threading::{
    CreateEventW, CreateMutexW, INFINITE, ResetEvent, SetEvent, WaitForSingleObject,
};
use windows::core::{HSTRING, Result};

/// Set by the next application.
pub struct CloseRequest(HANDLE);

// SAFETY: Windows allows waiting for an event on any thread.
unsafe impl Send for CloseRequest {}

impl CloseRequest {
    /// Blocks the thread until another application wants to take over.
    pub fn wait(self) {
        unsafe { WaitForSingleObject(self.0, INFINITE) };
    }
}

/// Asks a running application to close and waits for that. Windows ends the claim with the calling thread.
pub fn claim(name: &str, patience: Duration) -> std::result::Result<CloseRequest, String> {
    const TRY: Duration = Duration::from_millis(100);
    let claim = || -> Result<Option<CloseRequest>> {
        unsafe {
            let running = CreateMutexW(None, false, &HSTRING::from(format!("Local\\{name}")))?;
            let close = CreateEventW(None, false, false, &HSTRING::from(format!("Local\\{name}.close")))?;
            for _ in 0..patience.as_millis() / TRY.as_millis() {
                // "Abandoned": it ended without giving the mutex back, as every application here does.
                if [WAIT_OBJECT_0, WAIT_ABANDONED].contains(&WaitForSingleObject(running, TRY.as_millis() as u32)) {
                    // Meant for the one before.
                    ResetEvent(close)?;
                    return Ok(Some(CloseRequest(close)));
                }
                // Again each time, because a third application may have taken over in between.
                SetEvent(close)?;
            }
            Ok(None)
        }
    };
    claim().map_err(|e| e.message())?.ok_or_else(|| {
        "Another Voicemeeter Router is still running and does not close. End it in the Task Manager, then start again."
            .into()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;
    use std::thread;

    #[test]
    fn each_new_one_closes_the_one_before() {
        let name = format!("vmr-test-{}", std::process::id());
        let (closed, order) = channel();
        let start = |number: i32| {
            let (name, closed, (ready, is_ready)) = (name.clone(), closed.clone(), channel());
            let thread = thread::spawn(move || {
                let request = claim(&name, Duration::from_secs(10)).unwrap();
                ready.send(()).unwrap();
                request.wait();
                closed.send(number).unwrap();
            });
            is_ready.recv().unwrap();
            thread
        };
        let threads = [start(1), start(2), start(3)];
        assert_eq!([order.recv().unwrap(), order.recv().unwrap()], [1, 2]);
        assert!(order.recv_timeout(Duration::from_millis(300)).is_err(), "the newest one must stay");
        let _last = claim(&name, Duration::from_secs(10)).unwrap();
        threads.into_iter().for_each(|thread| thread.join().unwrap());
    }

    #[test]
    fn one_that_does_not_close_keeps_control() {
        let name = format!("vmr-stuck-{}", std::process::id());
        let _request = claim(&name, Duration::from_secs(1)).unwrap();
        let second = thread::spawn(move || claim(&name, Duration::from_millis(300)).err()).join().unwrap();
        assert!(second.unwrap().contains("does not close"));
    }
}
