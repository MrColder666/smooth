//! Everything written outside the data folder: starting with Windows, the installed copy, and
//! the connection to Claude Code. All of it belongs to the current user and can be undone.
use crate::win::{call, Call};
use smooth_core::i18n::tr;
use smooth_core::store::write_atomic;
use smooth_core::APP;
use smooth_platform::{apps, taskbar, util};
use std::io::{Read, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;
use windows::core::{w, Error, HSTRING};
use windows::Win32::Foundation::{CloseHandle, E_FAIL};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows::Win32::System::Diagnostics::ToolHelp::*;
use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows::Win32::System::Registry::HKEY_CURRENT_USER;
use windows::Win32::System::Threading::CREATE_NO_WINDOW;
use windows::Win32::UI::WindowsAndMessaging::*;

type Done = windows::core::Result<()>;

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// Task Manager's switch for it.
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
const REMOVE: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Smooth";

fn exe() -> PathBuf {
    std::env::current_exe().unwrap_or_default()
}
fn wrong(m: impl std::fmt::Display) -> Error {
    Error::new(E_FAIL, m.to_string())
}

fn schtasks(args: &[&str]) -> bool {
    Command::new("schtasks.exe")
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW.0)
        .status()
        .is_ok_and(|s| s.success())
}

/// The interactive task that runs Smooth at the same integrity as the apps it covers.
/// A low-level keyboard hook from a medium-integrity process does not see keys while an
/// elevated window is in front (UIPI).
const ELEVATED: &str = "Smooth Elevated";
/// The v0.5.6 at-logon task, kept only as a fallback and migrated away by install.
const LEGACY: &str = APP;
/// The SYSTEM waiter started at boot. It also carries a logon trigger because Windows
/// Fast Startup (the default here) skips boot triggers on Shut down -> power on.
const BOOT: &str = "Smooth Boot";
/// Pane's interactive task, launched by the same waiter.
const PANE: &str = "Pane";

fn task_exists_at(name: &str) -> bool {
    schtasks(&["/Query", "/TN", name])
}
fn delete_task_at(name: &str) {
    let _ = schtasks(&["/Delete", "/TN", name, "/F"]);
}
fn end_task_at(name: &str) {
    let _ = schtasks(&["/End", "/TN", name]);
}
fn start_named_task(name: &str) -> bool {
    schtasks(&["/Run", "/TN", name])
}
/// A fallback for machines where the boot waiter cannot be registered: start at logon
/// with the highest privileges.
fn create_logon_task(exe: &Path) -> bool {
    let target = format!("\"{}\"", exe.display());
    schtasks(&["/Create", "/TN", LEGACY, "/TR", &target, "/SC", "ONLOGON", "/RL", "HIGHEST", "/F"])
}
pub fn start_task() -> bool {
    start_named_task(ELEVATED)
}
/// A manual launch from Explorer is not elevated. When the elevated task exists,
/// hand the start to it so this Medium copy ends and the High copy takes over.
pub fn elevated_from_task() -> bool {
    !smooth_platform::wins::elevated(std::process::id()) && task_exists_at(ELEVATED) && start_task()
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}
fn user_of() -> String {
    match (std::env::var("USERDOMAIN"), std::env::var("USERNAME")) {
        (Ok(d), Ok(u)) if !d.is_empty() && !u.is_empty() => format!("{d}\\{u}"),
        (_, Ok(u)) => u,
        _ => String::new(),
    }
}
/// Task Scheduler is happiest with the UTF-16 XML it exports itself.
fn write_task_xml(name: &str, xml: &str) -> bool {
    let file = std::env::temp_dir().join(format!("smooth-task-{}-{}.xml", std::process::id(), name.replace(' ', "_")));
    let mut bytes = vec![0xFF, 0xFE];
    for u in xml.encode_utf16() {
        bytes.extend_from_slice(&u.to_le_bytes());
    }
    if std::fs::write(&file, bytes).is_err() {
        return false;
    }
    let text = file.to_string_lossy().to_string();
    let ok = schtasks(&["/Create", "/TN", name, "/XML", &text, "/F"]);
    let _ = std::fs::remove_file(&file);
    ok
}
/// An interactive, highest-privilege task for the current user, with no trigger unless
/// one is passed. Its start is controlled by the waiter (or by the user).
fn interactive_task_xml(user: &str, exe: &Path, triggers: &str, args: &str) -> String {
    let args = if args.is_empty() { String::new() } else { format!("<Arguments>{}</Arguments>", xml_escape(args)) };
    let user = xml_escape(user);
    let exe = xml_escape(&exe.to_string_lossy());
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-16\"?>\r\n\
<Task version=\"1.2\" xmlns=\"http://schemas.microsoft.com/windows/2004/02/mit/task\">\r\n\
<Triggers>{triggers}</Triggers>\r\n\
<Principals><Principal id=\"Author\"><UserId>{user}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>HighestAvailable</RunLevel></Principal></Principals>\r\n\
<Settings><MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy><DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries><StopIfGoingOnBatteries>false</StopIfGoingOnBatteries><AllowHardTerminate>true</AllowHardTerminate><StartWhenAvailable>false</StartWhenAvailable><RunOnlyIfNetworkAvailable>false</RunOnlyIfNetworkAvailable><AllowStartOnDemand>true</AllowStartOnDemand><Enabled>true</Enabled><Hidden>false</Hidden><RunOnlyIfIdle>false</RunOnlyIfIdle><WakeToRun>false</WakeToRun><ExecutionTimeLimit>PT0S</ExecutionTimeLimit><Priority>7</Priority></Settings>\r\n\
<Actions Context=\"Author\"><Exec><Command>{exe}</Command>{args}</Exec></Actions>\r\n\
</Task>\r\n"
    )
}
/// SYSTEM waits for the interactive desktop, then starts the per-user tasks. Boot starts
/// it before anyone logs on; the logon trigger covers Fast Startup, which skips BootTrigger.
fn boot_task_xml(user: &str, exe: &Path) -> String {
    let triggers = format!(
        "<BootTrigger><Enabled>true</Enabled></BootTrigger><LogonTrigger><Enabled>true</Enabled><UserId>{}</UserId></LogonTrigger>",
        xml_escape(user)
    );
    interactive_task_xml("S-1-5-18", exe, &triggers, "--boot-waiter")
        .replace(
            "<UserId>S-1-5-18</UserId><LogonType>InteractiveToken</LogonType>",
            "<UserId>S-1-5-18</UserId>",
        )
        .replace("<StartWhenAvailable>false</StartWhenAvailable>", "<StartWhenAvailable>true</StartWhenAvailable>")
}
fn create_user_task(name: &str, exe: &Path) -> bool {
    write_task_xml(name, &interactive_task_xml(&user_of(), exe, "", ""))
}
fn create_boot_task(exe: &Path) -> bool {
    write_task_xml(BOOT, &boot_task_xml(&user_of(), exe))
}
fn pane_exe() -> PathBuf {
    folder("LOCALAPPDATA", r"Programs\Pane\app\Pane.App.exe")
}
/// Smooth is being removed but Pane is not: keep Pane self-starting by giving its task
/// a logon trigger, since the waiter lives in Smooth.
fn pane_logon_fallback() {
    if !task_exists_at(PANE) {
        return;
    }
    let user = user_of();
    let triggers = format!("<LogonTrigger><Enabled>true</Enabled><UserId>{}</UserId></LogonTrigger>", xml_escape(&user));
    let _ = write_task_xml(PANE, &interactive_task_xml(&user, &pane_exe(), &triggers, ""));
}

/// Processes as (pid, session, image name), visible to the SYSTEM waiter.
fn session_processes() -> Vec<(u32, u32, String)> {
    let mut out = Vec::new();
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return out };
        let mut e = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(snap, &mut e).is_ok();
        while more {
            let len = e.szExeFile.iter().position(|&c| c == 0).unwrap_or(e.szExeFile.len());
            let name = String::from_utf16_lossy(&e.szExeFile[..len]);
            let mut session = 0u32;
            if ProcessIdToSessionId(e.th32ProcessID, &mut session).is_ok() {
                out.push((e.th32ProcessID, session, name));
            }
            more = Process32NextW(snap, &mut e).is_ok();
        }
        let _ = CloseHandle(snap);
    }
    out
}
/// The waiter itself is `smooth.exe --boot-waiter`, so it must not count its own
/// process as an already-running Smooth. Everything else with that image name is the
/// GUI (or its `--watch` companion), which does mean Smooth is up.
fn image_running(procs: &[(u32, u32, String)], image: &str) -> bool {
    procs.iter().any(|(pid, _, name)| *pid != std::process::id() && name.eq_ignore_ascii_case(image))
}

/// Runs as SYSTEM from the "Smooth Boot" task. It stays for the whole boot: when a user
/// signs in (and `explorer.exe` appears in an interactive session), it asks Task
/// Scheduler to start the highest-privilege Smooth and Pane tasks in that user's desktop.
/// It does nothing itself on the desktop, and restarts them on a later sign-in.
pub fn boot_waiter() {
    use std::collections::HashMap;
    use std::time::Instant;

    struct Launch {
        task: &'static str,
        image: &'static str,
        tries: u32,
        next: Instant,
    }
    let mut sessions: HashMap<u32, Vec<Launch>> = HashMap::new();
    loop {
        let now = Instant::now();
        let procs = session_processes();
        let mut interactive: Vec<u32> = Vec::new();
        for (_, session, name) in &procs {
            if *session > 0 && name.eq_ignore_ascii_case("explorer.exe") && !interactive.contains(session) {
                interactive.push(*session);
            }
        }
        // A session that disappears was signed out: look for it again next time.
        sessions.retain(|session, _| interactive.contains(session));
        for session in interactive {
            let launches = sessions.entry(session).or_insert_with(|| {
                let mut out = Vec::new();
                for (task, image) in [(ELEVATED, "smooth.exe"), (PANE, "Pane.App.exe")] {
                    if task_exists_at(task) && !image_running(&procs, image) {
                        let _ = start_named_task(task);
                        out.push(Launch { task, image, tries: 1, next: now + Duration::from_secs(5) });
                    }
                }
                out
            });
            let mut done = Vec::new();
            for (i, l) in launches.iter_mut().enumerate() {
                if image_running(&procs, l.image) || l.tries >= 12 {
                    done.push(i);
                } else if now >= l.next {
                    let _ = start_named_task(l.task);
                    l.tries += 1;
                    l.next = now + Duration::from_secs(5);
                }
            }
            for i in done.into_iter().rev() {
                launches.swap_remove(i);
            }
        }
        std::thread::sleep(Duration::from_secs(2));
    }
}

pub fn autostart() -> bool {
    let off = util::reg_bytes(HKEY_CURRENT_USER, APPROVED, APP).is_some_and(|b| b.first().is_some_and(|b| b & 1 != 0));
    task_exists_at(ELEVATED) || task_exists_at(LEGACY) || !off && util::reg_text(HKEY_CURRENT_USER, RUN, APP).is_some()
}
fn set_autostart_at(exe: &Path, on: bool) -> Done {
    util::reg_delete(HKEY_CURRENT_USER, APPROVED, APP);
    if on {
        if create_user_task(ELEVATED, exe) {
            if create_boot_task(exe) {
                let _ = util::reg_delete(HKEY_CURRENT_USER, RUN, APP);
                delete_task_at(LEGACY);
                return Ok(());
            }
            // The boot waiter could not be registered: keep the old elevated logon
            // task as a fallback so Smooth still starts, just at sign-in.
            if create_logon_task(exe) {
                let _ = util::reg_delete(HKEY_CURRENT_USER, RUN, APP);
                return Ok(());
            }
        }
        delete_task_at(ELEVATED);
        delete_task_at(BOOT);
        // Not elevated: the user can still turn autostart on; a later elevated
        // install or settings change moves it to the tasks above.
        util::reg_set_text(HKEY_CURRENT_USER, RUN, APP, &format!("\"{}\"", exe.display()))
    } else {
        delete_task_at(ELEVATED);
        delete_task_at(LEGACY);
        util::reg_delete(HKEY_CURRENT_USER, RUN, APP);
        // The waiter is shared with Pane, so it stays while Pane still uses it.
        if !task_exists_at(PANE) {
            end_task_at(BOOT);
            delete_task_at(BOOT);
        }
        Ok(())
    }
}
pub fn set_autostart(on: bool) -> Done {
    set_autostart_at(&exe(), on)
}

fn folder(var: &str, rest: &str) -> PathBuf {
    PathBuf::from(std::env::var_os(var).unwrap_or_default()).join(rest)
}
fn home() -> PathBuf {
    folder("LOCALAPPDATA", r"Programs\Smooth")
}
fn shortcut() -> PathBuf {
    folder("APPDATA", r"Microsoft\Windows\Start Menu\Programs\Smooth.lnk")
}

/// Ask the running copy to leave, and wait until its file is free.
fn stop(file: &Path) -> Done {
    call(Call::Quit);
    for _ in 0..60 {
        if !file.exists() || std::fs::OpenOptions::new().write(true).open(file).is_ok() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Err(wrong(tr("Smooth is still running")))
}

/// Copy this program to the user's programs, with a shortcut and an entry in Installed apps.
pub fn install() -> Done {
    // Shortcuts are written by a COM object.
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? };
    let (from, to) = (exe(), home().join("smooth.exe"));
    let was_starting = autostart();
    if task_exists_at(BOOT) {
        // The SYSTEM waiter runs from the file that is about to be replaced.
        end_task_at(BOOT);
        std::thread::sleep(Duration::from_millis(800));
    }
    if from != to {
        stop(&to)?;
        std::fs::create_dir_all(home()).map_err(wrong)?;
        std::fs::copy(&from, &to).map_err(wrong)?;
    }
    let path = to.to_string_lossy();
    apps::write_link(&shortcut(), &path, "", tr("A shell for Windows 11"))?;
    let size = to.metadata().map(|m| m.len() / 1024).unwrap_or(0) as u32;
    for (k, v) in [
        ("DisplayName", APP),
        ("DisplayVersion", env!("CARGO_PKG_VERSION")),
        ("Publisher", env!("CARGO_PKG_AUTHORS")),
        ("DisplayIcon", &path),
        ("InstallLocation", &home().to_string_lossy()),
        ("UninstallString", &format!("\"{path}\" --uninstall")),
    ] {
        util::reg_set_text(HKEY_CURRENT_USER, REMOVE, k, v)?;
    }
    for (k, v) in [("EstimatedSize", size), ("NoModify", 1), ("NoRepair", 1)] {
        util::reg_set_u32(HKEY_CURRENT_USER, REMOVE, k, v)?;
    }
    if was_starting {
        // Keep the user's choice, but start the installed copy from the elevated
        // logon task rather than a medium-integrity Run entry.
        set_autostart_at(&to, true)?;
    }
    if from != to {
        Command::new(&to).spawn().map_err(wrong)?;
    }
    if was_starting {
        // Bring the waiter back for the rest of this boot (normally it is started
        // by its boot/logon trigger; ending it above stopped that instance).
        let _ = start_named_task(BOOT);
    }
    Ok(())
}

/// After an update: *Installed apps* in Windows should show the version that is there now.
pub fn refresh() {
    let to = home().join("smooth.exe");
    if exe() != to || util::reg_text(HKEY_CURRENT_USER, REMOVE, "DisplayVersion").is_none() {
        return;
    }
    let size = to.metadata().map(|m| m.len() / 1024).unwrap_or(0) as u32;
    let _ = util::reg_set_text(HKEY_CURRENT_USER, REMOVE, "DisplayVersion", env!("CARGO_PKG_VERSION"));
    let _ = util::reg_set_u32(HKEY_CURRENT_USER, REMOVE, "EstimatedSize", size);
}

/// Undo all of it. Settings and lists are deleted only when the user says so.
pub fn uninstall() -> Done {
    let ask = |text: &str, kind| unsafe { MessageBoxW(None, &HSTRING::from(text), &HSTRING::from(APP), kind | MB_SETFOREGROUND) };
    if ask(tr("Remove Smooth from this computer?"), MB_YESNO | MB_ICONQUESTION) != IDYES {
        return Ok(());
    }
    let to = home().join("smooth.exe");
    call(Call::Quit);
    std::thread::sleep(Duration::from_millis(1500));
    taskbar::restore();
    if claude_undo().is_ok() {
        // Both were only there to give the status line back.
        for f in [earlier_line(), before_us(&claude_settings())] {
            let _ = std::fs::remove_file(f);
        }
    }
    set_autostart(false)?;
    // The boot waiter lives in this program: stop it before removing the file.
    end_task_at(BOOT);
    delete_task_at(BOOT);
    // Pane shared the waiter; without Smooth it falls back to starting at sign-in.
    pane_logon_fallback();
    let _ = std::fs::remove_file(shortcut());
    crate::update::clean_beside(&to);
    util::reg_delete_tree(HKEY_CURRENT_USER, REMOVE);
    // A folder chosen by a variable may hold more than our files.
    let ours = std::env::var_os("SMOOTH_HOME").is_none() && util::data_dir().exists();
    if ours && ask(tr("Delete your settings, notes and lists too?"), MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2) == IDYES {
        let _ = std::fs::remove_dir_all(util::data_dir());
    } else if ours {
        smooth_core::store::forget(&util::data_dir());
    }
    ask(tr("Smooth has been removed."), MB_OK | MB_ICONINFORMATION);
    if exe() == to {
        // A running program cannot delete itself, so a command does it a moment later:
        // this one file, and its folder if nothing else is in it.
        let line = format!("/C ping -n 4 127.0.0.1 >nul & del /q \"{}\" & rmdir \"{}\"", to.display(), home().display());
        Command::new("cmd.exe").raw_arg(line).current_dir(std::env::temp_dir()).creation_flags(CREATE_NO_WINDOW.0).spawn().map_err(wrong)?;
    } else {
        let _ = std::fs::remove_file(&to);
        let _ = std::fs::remove_dir(home());
    }
    Ok(())
}

pub fn failed(e: &Error) {
    if std::env::var_os("SMOOTH_TEST").is_some() {
        return eprintln!("{e}");
    }
    unsafe {
        MessageBoxW(None, &HSTRING::from(e.message()), w!("Smooth"), MB_OK | MB_ICONERROR);
    }
}

// Claude Code tells its status line command how much of the limits is used. Being that command
// is the documented way to know, and needs no access to the user's account.

const FLAG: &str = "--claude-statusline";

fn claude_settings() -> PathBuf {
    std::env::var_os("CLAUDE_CONFIG_DIR").map(PathBuf::from).unwrap_or_else(|| folder("USERPROFILE", ".claude")).join("settings.json")
}
/// How the settings of Claude Code were before Smooth first changed them.
fn before_us(settings: &Path) -> PathBuf {
    settings.with_extension("json.before-smooth")
}
/// The status line the user had before, which keeps working.
fn earlier_line() -> PathBuf {
    util::data_dir().join("claude-line.txt")
}
fn read_settings() -> Result<serde_json::Map<String, serde_json::Value>, String> {
    let p = claude_settings();
    match std::fs::read_to_string(&p) {
        Ok(t) if t.trim().is_empty() => Ok(Default::default()),
        Ok(t) => match serde_json::from_str(t.trim_start_matches('\u{feff}')) {
            Ok(serde_json::Value::Object(m)) => Ok(m),
            // Better not to touch a file we do not understand.
            _ => Err(format!("{}: {}", tr("This file cannot be read"), p.display())),
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Default::default()),
        Err(e) => Err(e.to_string()),
    }
}
fn write_settings(m: serde_json::Map<String, serde_json::Value>) -> Result<(), String> {
    let text = serde_json::to_string_pretty(&serde_json::Value::Object(m)).map_err(|e| e.to_string())?;
    write_atomic(&claude_settings(), (text + "\n").as_bytes()).map_err(|e| e.to_string())
}
fn line_of(m: &serde_json::Map<String, serde_json::Value>) -> Option<&str> {
    m.get("statusLine")?.get("command")?.as_str()
}
/// Connected, and to a copy of Smooth that is still there: whoever moves or deletes it can connect again.
pub fn claude_ready() -> bool {
    read_settings().is_ok_and(|m| line_of(&m).is_some_and(|l| l.contains(FLAG) && copy(l).is_none_or(|p| p.is_file())))
}
/// Which copy of Smooth a status line runs. `None` if that is not plain to see: whoever has put a command of their own around it knows better.
fn copy(line: &str) -> Option<&Path> {
    let before = line.split_once(FLAG)?.0.trim();
    let p = before.strip_prefix('"').and_then(|p| p.strip_suffix('"')).unwrap_or(before);
    (Path::new(p).is_absolute() && !p.contains('"') && p.matches(':').count() == 1).then_some(Path::new(p))
}
/// Called only when the user asks for it.
pub fn claude_setup() -> Result<(), String> {
    let mut m = read_settings()?;
    let p = claude_settings();
    if !p.parent().is_some_and(|d| d.is_dir()) {
        return Err(tr("Claude Code was not found on this computer").into());
    }
    match line_of(&m) {
        Some(c) if c.contains(FLAG) => {}
        Some(c) => write_atomic(&earlier_line(), c.as_bytes()).map_err(|e| e.to_string())?,
        None => {
            let _ = std::fs::remove_file(earlier_line());
        }
    }
    let copy = before_us(&p);
    if p.exists() && !copy.exists() {
        std::fs::copy(&p, &copy).map_err(|e| e.to_string())?;
    }
    // Runs in whatever shell Claude Code uses: forward slashes work in all of them.
    let path = util::short_path(&exe()).replace('\\', "/");
    let path = if path.contains(' ') { format!("\"{path}\"") } else { path };
    let mut line = m.get("statusLine").and_then(|l| l.as_object()).cloned().unwrap_or_default();
    line.insert("type".into(), "command".into());
    line.insert("command".into(), format!("{path} {FLAG}").into());
    m.insert("statusLine".into(), line.into());
    write_settings(m)
}
/// Give the user their own status line back, and forget what Claude Code told.
pub fn claude_undo() -> Result<(), String> {
    let _ = std::fs::remove_file(crate::jobs::claude_file());
    let mut m = read_settings()?;
    if !line_of(&m).is_some_and(|c| c.contains(FLAG)) {
        return Ok(());
    }
    match std::fs::read_to_string(earlier_line()) {
        Ok(c) => m["statusLine"]["command"] = c.into(),
        Err(_) => {
            m.shift_remove("statusLine");
        }
    }
    write_settings(m)
}

/// Windows would look in its own folder first and find the `bash` of its Linux subsystem there.
fn git_bash() -> Option<PathBuf> {
    let windows = std::env::var("SystemRoot").unwrap_or("C:\\Windows".into()).to_lowercase();
    let path = std::env::var_os("PATH")?;
    let told = std::env::var_os("CLAUDE_CODE_GIT_BASH_PATH").map(PathBuf::from);
    let found = std::env::split_paths(&path).filter(|d| {
        let d = d.to_string_lossy().to_lowercase();
        !d.starts_with(&windows) && !d.contains("windowsapps")
    });
    told.into_iter().chain(found.map(|d| d.join("bash.exe"))).find(|p| p.is_file())
}

/// The status line itself: remember the limits, then print what the user's own line prints.
pub fn claude_line() {
    let mut json = String::new();
    let _ = std::io::stdin().read_to_string(&mut json);
    let plan = smooth_core::usage::claude(&json, util::now());
    if plan.is_some() {
        let _ = write_atomic(&crate::jobs::claude_file(), json.as_bytes());
    }
    if let Ok(line) = std::fs::read_to_string(earlier_line()) {
        let bash = (std::env::var_os("MSYSTEM").is_some() || std::env::var_os("SHELL").is_some()).then(git_bash).flatten();
        let args = if bash.is_some() { &["-c"][..] } else { &["-NoProfile", "-Command"][..] };
        let mut c = Command::new(bash.unwrap_or("powershell.exe".into()));
        c.args(args).arg(line).stdin(Stdio::piped()).creation_flags(CREATE_NO_WINDOW.0);
        if let Ok(mut p) = c.spawn() {
            if let Some(mut i) = p.stdin.take() {
                let _ = i.write_all(json.as_bytes());
            }
            let _ = p.wait();
            return;
        }
    }
    let v: serde_json::Value = serde_json::from_str(&json).unwrap_or_default();
    let ai = smooth_core::config::Config::load(&crate::app::file("config.toml")).ai;
    let left = if ai.count == smooth_core::config::Count::Left { " left" } else { "" };
    let mut out = v.pointer("/model/display_name").and_then(|m| m.as_str()).unwrap_or("Claude").to_string();
    for w in plan.iter().flat_map(|p| &p.windows) {
        out += &format!(" · {} {:.0}%{left}", if w.length < 86400 { "5h" } else { "7d" }, ai.shown(w.used / 100.0) * 100.0);
    }
    println!("{out}");
}

#[cfg(test)]
mod tests {
    use super::copy;
    use std::path::Path;

    #[test]
    fn knows_which_copy_a_status_line_runs() {
        assert_eq!(copy("C:/Apps/smooth.exe --claude-statusline"), Some(Path::new("C:/Apps/smooth.exe")));
        assert_eq!(copy("\"C:/My Apps/smooth.exe\" --claude-statusline"), Some(Path::new("C:/My Apps/smooth.exe")));
        for own in [
            "bash -c 'C:/Apps/smooth.exe --claude-statusline | head -1'",
            "& \"C:/Apps/smooth.exe\" --claude-statusline",
            "C:/wrap.exe C:/Apps/smooth.exe --claude-statusline",
            "~/smooth.exe --claude-statusline",
            "ccusage statusline",
        ] {
            assert_eq!(copy(own), None, "{own}");
        }
    }
}
