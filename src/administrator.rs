//! Hotkeys over programs that run as administrator: the copy, the task and the process with administrator rights.
//! Names and rights: contracts/external-interfaces.md of spec 006.

use crate::app::TITLE;
use crate::{keys, programs};
use std::ffi::c_void;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use windows::Win32::Foundation::{
    CloseHandle, ERROR_CANCELLED, ERROR_FILE_NOT_FOUND, ERROR_NOT_SUPPORTED, ERROR_TIMEOUT, HANDLE, HLOCAL, LocalFree,
    WAIT_OBJECT_0,
};
use windows::Win32::Security::Authorization::ConvertSidToStringSidW;
use windows::Win32::Security::{
    GetTokenInformation, TOKEN_ELEVATION, TOKEN_ELEVATION_TYPE, TOKEN_INFORMATION_CLASS, TOKEN_QUERY, TOKEN_USER,
    TokenElevation, TokenElevationType, TokenElevationTypeLimited, TokenUser,
};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
};
use windows::Win32::System::TaskScheduler::{
    IRegisteredTask, ITaskFolder, ITaskService, TASK_CREATE, TASK_DONT_ADD_PRINCIPAL_ACE, TASK_LOGON_INTERACTIVE_TOKEN,
    TaskScheduler,
};
use windows::Win32::System::Threading::{
    GetCurrentProcess, GetExitCodeProcess, INFINITE, OpenProcess, OpenProcessToken, PROCESS_SYNCHRONIZE,
    PROCESS_TERMINATE, TerminateProcess, WaitForSingleObject,
};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Shell::{
    FOLDERID_ProgramFiles, KF_FLAG_DEFAULT, SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS,
    SHELLEXECUTEINFOW, SHGetKnownFolderPath, ShellExecuteExW,
};
use windows::core::{BSTR, HRESULT, HSTRING, PCWSTR, PWSTR, Result, w};

/// Also of the folder of the copy. Not the name of the application, which may be installed under that one day.
const TASK: &str = "Voicemeeter Router keys";

const ALLOW: &str = "--allow-keys";
const FORBID: &str = "--forbid-keys";

/// Of the messages between the two processes.
pub const VERSION: u32 = 1000;

/// What the executable is started for instead of the application.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Job {
    Allow,
    Forbid,
    Watch,
}

impl Job {
    /// From the arguments, the first of which is the program.
    pub fn from(arguments: impl Iterator<Item = String>) -> Option<Self> {
        let mut arguments = arguments.skip(1);
        let (argument, None) = (arguments.next()?, arguments.next()) else { return None };
        match argument.as_str() {
            ALLOW => Some(Self::Allow),
            FORBID => Some(Self::Forbid),
            "--watch-keys" => Some(Self::Watch),
            _ => None,
        }
    }

    /// The exit code for it: 0, or Windows' error.
    fn run(self) -> i32 {
        let done = match self {
            Self::Allow => allow(),
            Self::Forbid => forbid(),
            Self::Watch => keys::report(),
        };
        done.err().map_or(0, |e| e.code().0)
    }
}

/// The exit code, if this process is not meant to be the application.
pub fn start(arguments: impl Iterator<Item = String>) -> Option<i32> {
    let job = Job::from(arguments);
    // Started in another way, the copy would be ended by its own removal.
    if job != Some(Job::Watch) && copy().is_ok_and(|copy| programs::is_of(std::process::id(), &copy)) {
        return Some(ERROR_NOT_SUPPORTED.to_hresult().0);
    }
    job.map(Job::run)
}

/// What Windows says about the user and this process.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Account {
    /// This process has administrator rights.
    Administrator,
    /// The user can give them.
    CanAllow,
    CannotAllow,
}

/// The second process.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Part {
    /// Not needed yet, or started less than 10 seconds ago.
    Waiting,
    /// With its version.
    Reported(u32),
    /// It has ended, or has not reported in time.
    Gone,
}

/// "Over programs that run as administrator" in data-model.md.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Administrator {
    NotNeeded,
    NotPossible,
    Off,
    Asking,
    Starting,
    Works,
    DoesNotWork,
    Outdated,
}

impl Account {
    pub fn new() -> Result<Self> {
        let (elevation, kind) = (token(TokenElevation)?, token(TokenElevationType)?);
        // SAFETY: both are plain numbers, which Windows has filled in completely.
        let (elevation, kind) = unsafe {
            (
                elevation.as_ptr().cast::<TOKEN_ELEVATION>().read_unaligned(),
                kind.as_ptr().cast::<TOKEN_ELEVATION_TYPE>().read_unaligned(),
            )
        };
        Ok(if elevation.TokenIsElevated != 0 {
            Self::Administrator
        } else if kind == TokenElevationTypeLimited {
            Self::CanAllow
        } else {
            Self::CannotAllow
        })
    }
}

impl Administrator {
    /// `asking`: Windows' permission window is open. `allowed`: the task exists.
    pub fn new(account: Account, asking: bool, allowed: bool, part: Part) -> Self {
        match (account, part) {
            (Account::Administrator, _) => Self::NotNeeded,
            (Account::CannotAllow, _) => Self::NotPossible,
            _ if asking => Self::Asking,
            _ if !allowed => Self::Off,
            (_, Part::Waiting) => Self::Starting,
            (_, Part::Reported(VERSION)) => Self::Works,
            (_, Part::Reported(_)) => Self::Outdated,
            (_, Part::Gone) => Self::DoesNotWork,
        }
    }
}

/// What the page needs from Windows, so that it can be tested without it. All but `account` may take long.
pub trait Permission: Send + Sync {
    fn account(&self) -> Account;
    /// Whether the task is there.
    fn is_allowed(&self) -> bool;
    /// Switches it on or off. Windows asks the user meanwhile.
    fn ask(&self, on: bool) -> std::result::Result<(), String>;
    /// Starts the second process, without a question.
    fn start(&self) -> std::result::Result<(), String>;
}

pub struct Windows;

impl Permission for Windows {
    fn account(&self) -> Account {
        Account::new().unwrap_or_else(|e| {
            log::error!("Windows does not tell the rights of the user: {e}");
            Account::CannotAllow
        })
    }

    fn is_allowed(&self) -> bool {
        task().is_ok()
    }

    fn ask(&self, on: bool) -> std::result::Result<(), String> {
        run_with_rights(if on { ALLOW } else { FORBID }).map_err(|e| {
            if e.code() == ERROR_CANCELLED.to_hresult() { "You did not allow it.".into() } else { e.message() }
        })
    }

    fn start(&self) -> std::result::Result<(), String> {
        task().and_then(|task| unsafe { task.Run(&VARIANT::default()) }).map(drop).map_err(|e| e.message())
    }
}

fn task() -> Result<IRegisteredTask> {
    unsafe { tasks()?.GetTask(&TASK.into()) }
}

/// Starts this program again through Windows' permission window, and waits for its end.
fn run_with_rights(argument: &str) -> Result<()> {
    let (program, argument) = (HSTRING::from(std::env::current_exe()?.as_os_str()), HSTRING::from(argument));
    let mut how = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        // Errors come back to the page instead of a window.
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
        lpVerb: w!("runas"),
        lpFile: PCWSTR(program.as_ptr()),
        lpParameters: PCWSTR(argument.as_ptr()),
        ..Default::default()
    };
    let mut code = 0;
    // SAFETY: the texts live until the call returns. The handle is closed once, after its last use.
    unsafe {
        _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        ShellExecuteExW(&mut how)?;
        WaitForSingleObject(how.hProcess, INFINITE);
        let read = GetExitCodeProcess(how.hProcess, &mut code);
        _ = CloseHandle(how.hProcess);
        read?;
    }
    HRESULT(code as i32).ok()
}

/// The task as XML for the Task Scheduler. `user` is a SID, such as S-1-5-21-1-2-3-1001.
fn description(program: &Path, user: &str) -> String {
    let program = program.display().to_string().replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    format!(
        r#"<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo>
    <Description>Lets the hotkeys of {TITLE} act over programs that run as administrator. Made and removed by its switch.</Description>
  </RegistrationInfo>
  <Principals>
    <Principal id="user">
      <UserId>{user}</UserId>
      <LogonType>InteractiveToken</LogonType>
      <RunLevel>HighestAvailable</RunLevel>
    </Principal>
  </Principals>
  <Settings>
    <AllowStartOnDemand>true</AllowStartOnDemand>
    <MultipleInstancesPolicy>Parallel</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
    <Priority>5</Priority>
  </Settings>
  <Actions Context="user">
    <Exec>
      <Command>{program}</Command>
      <Arguments>--watch-keys</Arguments>
    </Exec>
  </Actions>
</Task>"#
    )
}

/// The owner of the task and who may do what with it, as SDDL.
fn rights(user: &str) -> String {
    format!("O:BAD:P(A;;FA;;;BA)(A;;FA;;;SY)(A;;FRFX;;;{user})")
}

/// Everything from before goes first. An older task of this name would keep its owner and its rights.
fn allow() -> Result<()> {
    forbid()?;
    let made = make();
    if made.is_err() {
        _ = forbid();
    }
    made
}

fn make() -> Result<()> {
    let copy = copy()?;
    // Fails if something else is left in there.
    copy.parent().map_or(Ok(()), fs::create_dir)?;
    fs::copy(std::env::current_exe()?, &copy)?;
    let user = user()?;
    let (xml, rights) = (description(&copy, &user).into(), VARIANT::from(rights(&user).as_str()));
    let none = VARIANT::default();
    let how = TASK_CREATE.0 | TASK_DONT_ADD_PRINCIPAL_ACE.0;
    // SAFETY: all values live until the call returns.
    unsafe { tasks()?.RegisterTask(&TASK.into(), &xml, how, &none, &none, TASK_LOGON_INTERACTIVE_TOKEN, &rights)? };
    Ok(())
}

/// Ends with no error if there is nothing to remove.
fn forbid() -> Result<()> {
    let copy = copy()?;
    end(&copy)?;
    let gone = |result: io::Result<()>| match result {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    };
    gone(fs::remove_file(&copy))?;
    copy.parent().map_or(Ok(()), |folder| gone(fs::remove_dir(folder)))?;
    // Last, because the switch shows whether it is there: on, as long as anything is left.
    match unsafe { tasks()?.DeleteTask(&TASK.into(), 0) } {
        Err(e) if e.code() != ERROR_FILE_NOT_FOUND.to_hresult() => Err(e),
        _ => Ok(()),
    }
}

/// Ends all processes of this program.
fn end(program: &Path) -> Result<()> {
    for process in programs::running(program) {
        // SAFETY: the handle is closed once, after its last use.
        unsafe {
            // Gone in the meantime.
            let Ok(handle) = OpenProcess(PROCESS_TERMINATE | PROCESS_SYNCHRONIZE, false, process) else { continue };
            // Asked again, because Windows gives the number of an ended process to another one, but not while it is open.
            if !programs::is_of(process, program) {
                _ = CloseHandle(handle);
                continue;
            }
            let ended = TerminateProcess(handle, 0);
            // Its file can be deleted only after that. One that was ending already counts as well.
            let gone = WaitForSingleObject(handle, 5000) == WAIT_OBJECT_0;
            _ = CloseHandle(handle);
            if !gone {
                ended?;
                return Err(ERROR_TIMEOUT.into());
            }
        }
    }
    Ok(())
}

/// Where the copy is. Asked from Windows, because a program without rights can change the environment.
pub fn copy() -> Result<PathBuf> {
    // SAFETY: Windows makes the text, which is freed once, after its last use.
    let folder = unsafe {
        let text = SHGetKnownFolderPath(&FOLDERID_ProgramFiles, KF_FLAG_DEFAULT, None)?;
        let folder = text.to_hstring().to_os_string();
        CoTaskMemFree(Some(text.0.cast()));
        folder
    };
    Ok(Path::new(&folder).join(TASK).join("voicemeeter-router-keys.exe"))
}

fn tasks() -> Result<ITaskFolder> {
    let none = VARIANT::default();
    unsafe {
        // Fails if this thread uses COM in another way already, which does as well.
        _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let service: ITaskService = CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER)?;
        service.Connect(&none, &none, &none, &none)?;
        service.GetFolder(&BSTR::from(r"\"))
    }
}

/// The SID of the user of this process.
fn user() -> Result<String> {
    let token = token(TokenUser)?;
    // SAFETY: `token` holds the SID that the entry points to. Windows makes the text, which is freed once.
    unsafe {
        let user = token.as_ptr().cast::<TOKEN_USER>().read_unaligned();
        let mut text = PWSTR::null();
        ConvertSidToStringSidW(user.User.Sid, &mut text)?;
        let sid = text.to_hstring().to_string_lossy();
        LocalFree(Some(HLOCAL(text.0.cast::<c_void>())));
        Ok(sid)
    }
}

/// What Windows knows about the user of this process and its rights.
fn token(what: TOKEN_INFORMATION_CLASS) -> Result<Vec<u8>> {
    // SAFETY: Windows writes at most as many bytes as it is told. The handle is closed once.
    unsafe {
        let mut token = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token)?;
        let mut size = 0;
        // Fails, but says how much is needed.
        _ = GetTokenInformation(token, what, None, 0, &mut size);
        let mut bytes = vec![0; size as usize];
        let read = GetTokenInformation(token, what, Some(bytes.as_mut_ptr().cast()), size, &mut size);
        _ = CloseHandle(token);
        read.map(|()| bytes)
    }
}

#[cfg(test)]
pub mod fake {
    use super::*;
    use std::sync::Mutex;

    pub struct Fake {
        pub account: Account,
        pub allowed: Mutex<bool>,
        /// What the user and Windows answer next.
        pub refuses: Mutex<Option<String>>,
        /// How often the second process was started.
        pub starts: Mutex<u32>,
    }

    impl Fake {
        pub fn new(account: Account, allowed: bool) -> Self {
            Self { account, allowed: allowed.into(), refuses: None.into(), starts: 0.into() }
        }

        fn answer(&self) -> std::result::Result<(), String> {
            self.refuses.lock().unwrap().take().map_or(Ok(()), Err)
        }
    }

    impl Permission for Fake {
        fn account(&self) -> Account {
            self.account
        }
        fn is_allowed(&self) -> bool {
            *self.allowed.lock().unwrap()
        }
        fn ask(&self, on: bool) -> std::result::Result<(), String> {
            self.answer()?;
            *self.allowed.lock().unwrap() = on;
            Ok(())
        }
        fn start(&self) -> std::result::Result<(), String> {
            *self.starts.lock().unwrap() += 1;
            self.answer()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ptr::null_mut;
    use windows::Win32::Foundation::{HLOCAL, LocalFree};
    use windows::Win32::Security::*;
    use windows::Win32::Storage::FileSystem::{
        FILE_ALL_ACCESS, FILE_GENERIC_EXECUTE, FILE_GENERIC_READ, FILE_GENERIC_WRITE,
    };
    use windows::Win32::System::Com::*;
    use windows::Win32::System::TaskScheduler::*;
    use windows::Win32::System::Variant::VARIANT;
    use windows::core::{BOOL, BSTR, Interface, PCWSTR};

    const USER: &str = "S-1-5-21-101-202-303-1007";

    #[test]
    fn only_an_exact_argument_on_its_own_selects_a_job() {
        let job = |args: &[&str]| Job::from(args.iter().map(|arg| arg.to_string()));
        assert_eq!(job(&[]), None);
        assert_eq!(job(&["router"]), None);
        assert_eq!(job(&["router", "--hidden"]), None);
        for (arg, expected) in
            [("--allow-keys", Job::Allow), ("--forbid-keys", Job::Forbid), ("--watch-keys", Job::Watch)]
        {
            assert_eq!(job(&["router", arg]), Some(expected));
            assert_eq!(job(&[arg]), None);
            assert_eq!(job(&["router", &arg.to_uppercase()]), None);
            assert_eq!(job(&["router", &arg[1..]]), None);
            assert_eq!(job(&["router", &format!("{arg} ")]), None);
            assert_eq!(job(&["router", arg, "extra"]), None);
            assert_eq!(job(&["router", "--hidden", arg]), None);
            assert_eq!(job(&["router", arg, "--hidden"]), None);
            assert_eq!(job(&["router", arg, arg]), None);
        }
    }

    #[test]
    fn the_first_matching_administrator_state_wins() {
        use Administrator::*;
        use Part::*;
        for (part, on) in [
            (Waiting, Starting),
            (Reported(VERSION), Works),
            (Gone, DoesNotWork),
            (Reported(VERSION - 1), Outdated),
            (Reported(VERSION + 1), Outdated),
        ] {
            for (asking, allowed, expected) in
                [(false, false, Off), (true, false, Asking), (true, true, Asking), (false, true, on)]
            {
                for (account, state) in [
                    (Account::Administrator, NotNeeded),
                    (Account::CannotAllow, NotPossible),
                    (Account::CanAllow, expected),
                ] {
                    assert_eq!(
                        Administrator::new(account, asking, allowed, part),
                        state,
                        "{account:?}, asking={asking}, allowed={allowed}, {part:?}"
                    );
                }
            }
        }
    }

    const PROGRAM: &str = r"C:\Program Files\Équipe & 音楽's tools\Voicemeeter Router\voicemeeter-router.exe";

    #[test]
    fn only_the_watcher_runs_on_demand_as_the_user_with_highest_rights() -> windows::core::Result<()> {
        let xml = description(Path::new(PROGRAM), USER);
        struct Com;
        impl Drop for Com {
            fn drop(&mut self) {
                unsafe { CoUninitialize() }
            }
        }
        // Each getter writes its result to an out parameter.
        macro_rules! get {
            ($object:ident.$property:ident) => {{
                let mut value = Default::default();
                $object.$property(&mut value)?;
                value
            }};
        }
        // SAFETY: COM stays on this thread. Only a new in-memory definition is used.
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
            let _com = Com;
            let service: ITaskService = CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER)?;
            let empty = VARIANT::default();
            service.Connect(&empty, &empty, &empty, &empty)?;
            let task = service.NewTask(0)?;
            task.SetXmlText(&BSTR::from(xml.as_str()))?;
            let principal = task.Principal()?;
            assert_eq!(get!(principal.UserId), BSTR::from(USER));
            assert_eq!(get!(principal.LogonType), TASK_LOGON_INTERACTIVE_TOKEN);
            assert_eq!(get!(principal.RunLevel), TASK_RUNLEVEL_HIGHEST);
            let triggers = task.Triggers()?;
            assert_eq!(get!(triggers.Count), 0);
            let actions = task.Actions()?;
            assert_eq!(get!(actions.Count), 1);
            let exec: IExecAction = actions.get_Item(1)?.cast()?;
            assert_eq!(get!(exec.Path), BSTR::from(PROGRAM));
            assert_eq!(get!(exec.Arguments), BSTR::from("--watch-keys"));
            let settings = task.Settings()?;
            assert!(get!(settings.Enabled).as_bool());
            assert!(get!(settings.AllowDemandStart).as_bool());
            assert!(!get!(settings.DisallowStartIfOnBatteries).as_bool());
            assert!(!get!(settings.StopIfGoingOnBatteries).as_bool());
            assert!(!get!(settings.RunOnlyIfIdle).as_bool());
            assert!(!get!(settings.RunOnlyIfNetworkAvailable).as_bool());
            assert_eq!(get!(settings.MultipleInstances), TASK_INSTANCES_PARALLEL);
            assert_eq!(get!(settings.Priority), 5, "normal; 7, the default, could delay keys");
            assert_eq!(get!(settings.ExecutionTimeLimit), BSTR::from("PT0S"));
        }
        Ok(())
    }

    // Win32_Security_Authorization is not enabled.
    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn ConvertStringSecurityDescriptorToSecurityDescriptorW(
            text: PCWSTR,
            revision: u32,
            descriptor: *mut PSECURITY_DESCRIPTOR,
            size: *mut u32,
        ) -> BOOL;
    }

    struct Descriptor(PSECURITY_DESCRIPTOR);

    impl Descriptor {
        fn parse(text: &str) -> Self {
            let wide: Vec<_> = text.encode_utf16().chain([0]).collect();
            let mut descriptor = PSECURITY_DESCRIPTOR::default();
            // SAFETY: Windows allocates the descriptor and Drop frees it.
            unsafe {
                ConvertStringSecurityDescriptorToSecurityDescriptorW(
                    PCWSTR(wide.as_ptr()),
                    1,
                    &mut descriptor,
                    null_mut(),
                )
                .ok()
                .unwrap();
            }
            Self(descriptor)
        }

        fn owner(&self) -> PSID {
            let mut owner = PSID::default();
            unsafe { GetSecurityDescriptorOwner(self.0, &mut owner, &mut BOOL::default()).unwrap() };
            assert!(!owner.0.is_null());
            owner
        }
    }

    impl Drop for Descriptor {
        fn drop(&mut self) {
            unsafe { _ = LocalFree(Some(HLOCAL(self.0.0))) }
        }
    }

    #[test]
    fn administrators_own_the_task_and_the_user_can_only_read_and_run_it() {
        let task = Descriptor::parse(&rights(USER));
        let admins = Descriptor::parse("O:BA");
        let system = Descriptor::parse("O:SY");
        let user = Descriptor::parse(&format!("O:{USER}"));
        let mapping = GENERIC_MAPPING {
            GenericRead: FILE_GENERIC_READ.0,
            GenericWrite: FILE_GENERIC_WRITE.0,
            GenericExecute: FILE_GENERIC_EXECUTE.0,
            GenericAll: FILE_ALL_ACCESS.0,
        };
        let mut expected = vec![
            (admins.owner(), FILE_ALL_ACCESS.0),
            (system.owner(), FILE_ALL_ACCESS.0),
            (user.owner(), FILE_GENERIC_READ.0 | FILE_GENERIC_EXECUTE.0),
        ];
        // SAFETY: all SIDs and ACEs belong to the live descriptors parsed by Windows.
        unsafe {
            EqualSid(task.owner(), admins.owner()).unwrap();
            let mut present = BOOL::default();
            let mut acl = null_mut();
            GetSecurityDescriptorDacl(task.0, &mut present, &mut acl, &mut BOOL::default()).unwrap();
            assert!(present.as_bool() && !acl.is_null());
            assert_eq!((*acl).AceCount, 3);
            for i in 0..3 {
                let mut raw = null_mut();
                GetAce(acl, i, &mut raw).unwrap();
                let header = &*raw.cast::<ACE_HEADER>();
                assert_eq!(header.AceType, 0, "only access-allowed entries");
                assert_eq!(header.AceFlags, 0);
                let ace = raw.cast::<ACCESS_ALLOWED_ACE>();
                let sid = PSID((&raw mut (*ace).SidStart).cast());
                let index =
                    expected.iter().position(|(who, _)| EqualSid(*who, sid).is_ok()).expect("unexpected trustee");
                let (_, allowed) = expected.remove(index);
                let mut mask = (*ace).Mask;
                MapGenericMask(&mut mask, &mapping);
                assert_eq!(mask, allowed, "entry {i}: {mask:#x} instead of {allowed:#x}");
            }
        }
    }

    #[test]
    fn ending_the_copy_leaves_other_processes_of_that_name_alone() {
        let system = Path::new(r"C:\Windows\System32\ping.exe");
        let start = |program: &Path| {
            std::process::Command::new(program)
                .args(["-n", "30", "127.0.0.1"])
                .stdout(std::process::Stdio::null())
                .spawn()
        };
        let folder = std::env::temp_dir().join(format!("vmr-end-{}", std::process::id()));
        fs::create_dir(&folder).unwrap();
        let copy = folder.join("PING.exe");
        fs::copy(system, &copy).unwrap();
        let (mut ours, mut other) = (start(&copy).unwrap(), start(system).unwrap());
        let found = programs::running(&copy);
        let ended = end(&copy);
        let other_runs = other.try_wait().unwrap().is_none();
        _ = (ours.kill(), other.kill(), ours.wait(), other.wait());
        // Possible only when the process is gone.
        fs::remove_dir_all(&folder).unwrap();
        assert_eq!((found, ended, other_runs), (vec![ours.id()], Ok(()), true));
        assert_eq!(end(&copy), Ok(()), "nothing to end");
    }

    #[test]
    fn windows_tells_who_the_user_is() {
        let whoami = std::process::Command::new("whoami").args(["/user", "/fo", "csv", "/nh"]).output().unwrap();
        let line = String::from_utf8_lossy(&whoami.stdout).into_owned();
        assert!(line.trim_end().ends_with(&format!("\"{}\"", user().unwrap())), "{line}");
        Account::new().unwrap();
        assert!(copy().unwrap().ends_with(r"Voicemeeter Router keys\voicemeeter-router-keys.exe"));
    }
}
