//! What the installer and the uninstaller do to the disk and the registry.
//! Everything is per user: no administrator rights are needed.

use std::io::{Cursor, Read};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};
use windows::core::{Interface, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, IPersistFile, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, TerminateProcess, WaitForSingleObject,
    PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE,
};
use windows::Win32::UI::Shell::{
    FOLDERID_Desktop, FOLDERID_LocalAppData, FOLDERID_Programs, FOLDERID_RoamingAppData,
    IShellLinkW, SHGetKnownFolderPath, ShellLink, KF_FLAG_DEFAULT,
};
use winreg::enums::HKEY_CURRENT_USER;
use winreg::RegKey;

pub const NAME: &str = "Alvuelo";
const EXE: &str = "alvuelo.exe";
const DATA: &str = "my.eyver.alvuelo";
/// The files this installer wrote, so removing touches nothing else.
const LIST: &str = "installed-files.txt";
const UNINSTALL: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Alvuelo";
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const NO_WINDOW: u32 = 0x0800_0000;

type Done<T = ()> = Result<T, String>;

fn known(id: &windows::core::GUID) -> Done<PathBuf> {
    unsafe {
        let path = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).map_err(|e| e.message())?;
        let text = path.to_string();
        windows::Win32::System::Com::CoTaskMemFree(Some(path.0 as *const _));
        text.map(PathBuf::from).map_err(|e| e.to_string())
    }
}

/// Where it is installed now, or where it would go.
pub fn folder() -> PathBuf {
    installed().unwrap_or_else(|| {
        known(&FOLDERID_LocalAppData)
            .unwrap_or_else(|_| std::env::temp_dir())
            .join("Programs")
            .join(NAME)
    })
}

pub fn installed() -> Option<PathBuf> {
    let key = RegKey::predef(HKEY_CURRENT_USER).open_subkey(UNINSTALL).ok()?;
    let folder: String = key.get_value("InstallLocation").ok()?;
    let folder = PathBuf::from(folder);
    folder.join(EXE).exists().then_some(folder)
}

/// A chosen folder always ends in its own "Alvuelo".
pub fn own_folder(chosen: &Path) -> PathBuf {
    let is_own = chosen
        .file_name()
        .is_some_and(|n| n.eq_ignore_ascii_case(NAME));
    if is_own {
        chosen.to_owned()
    } else {
        chosen.join(NAME)
    }
}

struct Owned(HANDLE);

impl Drop for Owned {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

/// The running processes of exactly this program file.
fn running(exe: &Path) -> Vec<Owned> {
    let mut found = Vec::new();
    unsafe {
        let Ok(list) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return found;
        };
        let list = Owned(list);
        let mut entry = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut more = Process32FirstW(list.0, &mut entry).is_ok();
        while more {
            let rights = PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE | PROCESS_TERMINATE;
            if let Ok(process) = OpenProcess(rights, false, entry.th32ProcessID) {
                let process = Owned(process);
                let mut path = [0u16; 1024];
                let mut length = path.len() as u32;
                let text = PWSTR(path.as_mut_ptr());
                let read =
                    QueryFullProcessImageNameW(process.0, PROCESS_NAME_WIN32, text, &mut length);
                let path = String::from_utf16_lossy(&path[..length as usize]);
                if read.is_ok() && Path::new(&path).as_os_str().eq_ignore_ascii_case(exe) {
                    found.push(process);
                }
            }
            more = Process32NextW(list.0, &mut entry).is_ok();
        }
    }
    found
}

/// Asks a running Alvuelo to close, and ends it only if it does not.
fn close_app(folder: &Path) -> Done {
    let exe = folder.join(EXE);
    let processes = running(&exe);
    if processes.is_empty() {
        return Ok(());
    }
    let _ = Command::new(&exe)
        .arg("--quit")
        .creation_flags(NO_WINDOW)
        .spawn();
    let until = Instant::now() + Duration::from_secs(6);
    for process in &processes {
        let left = until.saturating_duration_since(Instant::now());
        unsafe {
            if WaitForSingleObject(process.0, left.as_millis() as u32) != WAIT_OBJECT_0 {
                TerminateProcess(process.0, 0).map_err(|e| e.message())?;
                WaitForSingleObject(process.0, 3000);
            }
        }
    }
    Ok(())
}

fn at<E: std::fmt::Display>(path: &Path) -> impl Fn(E) -> String + '_ {
    move |error| format!("{}: {error}", path.display())
}

/// Unpacks the program into `folder`, reporting 0..=1.
fn unpack(payload: &[u8], folder: &Path, report: &dyn Fn(f32)) -> Done<u64> {
    let mut zip = zip::ZipArchive::new(Cursor::new(payload)).map_err(|e| e.to_string())?;
    if zip.is_empty() {
        return Err("This installer was built without the program".into());
    }
    let total: u64 = (0..zip.len())
        .map(|i| zip.by_index_raw(i).map_or(0, |f| f.size()))
        .sum();
    std::fs::create_dir_all(folder).map_err(at(folder))?;
    let mut names = Vec::new();
    let mut done = 0u64;
    let mut block = vec![0u8; 1 << 20];
    for i in 0..zip.len() {
        let mut file = zip.by_index(i).map_err(|e| e.to_string())?;
        let name = file.enclosed_name().ok_or("Unsafe name in the installer")?;
        let path = folder.join(&name);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(at(parent))?;
        }
        let mut out = std::fs::File::create(&path).map_err(at(&path))?;
        loop {
            let read = file.read(&mut block).map_err(at(&path))?;
            if read == 0 {
                break;
            }
            std::io::Write::write_all(&mut out, &block[..read]).map_err(at(&path))?;
            done += read as u64;
            report(done as f32 / total.max(1) as f32);
        }
        names.push(name.to_string_lossy().into_owned());
    }
    // Files of the previous version that this one no longer has.
    for old in listed(folder) {
        if !names.contains(&old) {
            let _ = std::fs::remove_file(folder.join(old));
        }
    }
    let list = folder.join(LIST);
    std::fs::write(&list, names.join("\n")).map_err(at(&list))?;
    Ok(total)
}

fn listed(folder: &Path) -> Vec<String> {
    let text = std::fs::read_to_string(folder.join(LIST)).unwrap_or_default();
    text.lines()
        .filter(|line| {
            let mut parts = Path::new(line).components();
            !line.is_empty() && parts.all(|c| matches!(c, std::path::Component::Normal(_)))
        })
        .map(str::to_owned)
        .collect()
}

fn shortcut(at_path: &Path, exe: &Path) -> Done {
    let wide = |path: &Path| -> Vec<u16> { path.as_os_str().encode_wide().chain([0]).collect() };
    let (target, place) = (wide(exe), wide(at_path));
    let folder = wide(exe.parent().unwrap_or(exe));
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let make = || -> windows::core::Result<()> {
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            link.SetPath(PCWSTR(target.as_ptr()))?;
            link.SetWorkingDirectory(PCWSTR(folder.as_ptr()))?;
            link.SetDescription(&HSTRING::from(NAME))?;
            link.cast::<IPersistFile>()?
                .Save(PCWSTR(place.as_ptr()), true)
        };
        make().map_err(|e| e.message())
    }
}

fn links() -> Vec<PathBuf> {
    [&FOLDERID_Programs, &FOLDERID_Desktop]
        .into_iter()
        .filter_map(|id| Some(known(id).ok()?.join("Alvuelo.lnk")))
        .collect()
}

pub struct Plan {
    pub folder: PathBuf,
    /// `None` leaves the desktop as it is (updates).
    pub desktop: Option<bool>,
}

pub fn install(payload: &[u8], plan: &Plan, report: &dyn Fn(f32)) -> Done {
    let before = installed();
    for folder in before.iter().chain([&plan.folder]) {
        close_app(folder)?;
    }
    let size = unpack(payload, &plan.folder, &|f| report(f * 0.94))?;
    // Moved to another folder: the old copy goes.
    if let Some(old) = before.filter(|old| *old != plan.folder) {
        remove_files(&old);
    }
    let exe = plan.folder.join(EXE);
    let start = known(&FOLDERID_Programs)?.join("Alvuelo.lnk");
    shortcut(&start, &exe)?;
    if plan.desktop == Some(true) {
        shortcut(&known(&FOLDERID_Desktop)?.join("Alvuelo.lnk"), &exe)?;
    }
    report(0.97);
    let register = || -> std::io::Result<()> {
        let (key, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(UNINSTALL)?;
        let remove = format!("\"{}\"", plan.folder.join("uninstall.exe").display());
        key.set_value("DisplayName", &NAME)?;
        key.set_value("DisplayVersion", &env!("CARGO_PKG_VERSION"))?;
        key.set_value("Publisher", &"eyvercv")?;
        key.set_value("DisplayIcon", &exe.as_os_str())?;
        key.set_value("InstallLocation", &plan.folder.as_os_str())?;
        key.set_value("UninstallString", &remove)?;
        key.set_value("URLInfoAbout", &"https://github.com/eyvercv/alvuelo")?;
        key.set_value("EstimatedSize", &((size / 1024) as u32))?;
        key.set_value("NoModify", &1u32)?;
        key.set_value("NoRepair", &1u32)
    };
    register().map_err(|e| e.to_string())?;
    report(1.0);
    Ok(())
}

pub fn open_app(folder: &Path) -> Done {
    let exe = folder.join(EXE);
    Command::new(&exe)
        .current_dir(folder)
        .spawn()
        .map(drop)
        .map_err(at(&exe))
}

/// Removes what the list names, then the folders left empty.
fn remove_files(folder: &Path) {
    let names = listed(folder);
    let mut folders: Vec<PathBuf> = vec![folder.to_owned()];
    for name in &names {
        let path = folder.join(name);
        let _ = std::fs::remove_file(&path);
        let mut parent = path.parent();
        while let Some(p) = parent.filter(|p| *p != folder) {
            if !folders.iter().any(|f| f == p) {
                folders.push(p.to_owned());
            }
            parent = p.parent();
        }
    }
    let _ = std::fs::remove_file(folder.join(LIST));
    folders.sort_by_key(|f| std::cmp::Reverse(f.components().count()));
    for folder in folders {
        // Only succeeds when empty, which is the point.
        let _ = std::fs::remove_dir(folder);
    }
}

pub fn uninstall(folder: &Path, with_data: bool, report: &dyn Fn(f32)) -> Done {
    close_app(folder)?;
    report(0.3);
    let exe = folder.join(EXE);
    remove_files(folder);
    if exe.exists() {
        return Err(format!("{}: in use", exe.display()));
    }
    report(0.7);
    for link in links() {
        let _ = std::fs::remove_file(link);
    }
    let user = RegKey::predef(HKEY_CURRENT_USER);
    if let Ok(run) = user.open_subkey_with_flags(RUN, winreg::enums::KEY_SET_VALUE) {
        for name in [NAME, "alvuelo"] {
            let _ = run.delete_value(name);
        }
    }
    let _ = user.delete_subkey_all(UNINSTALL);
    if with_data {
        for id in [&FOLDERID_RoamingAppData, &FOLDERID_LocalAppData] {
            let data = known(id)?.join(DATA);
            if data.exists() {
                std::fs::remove_dir_all(&data).map_err(at(&data))?;
            }
        }
    }
    report(1.0);
    Ok(())
}

/// A program cannot delete itself: the uninstaller goes on from a copy in the
/// temporary folder. Returns the install folder when this already is the copy.
pub fn from_a_copy() -> Option<PathBuf> {
    let mut args = std::env::args_os().skip(1);
    if args.next().is_some_and(|a| a == "--from") {
        return args.next().map(PathBuf::from);
    }
    let exe = std::env::current_exe().ok()?;
    let folder = exe.parent()?.to_owned();
    let copy = std::env::temp_dir().join(format!("alvuelo-uninstall-{}.exe", std::process::id()));
    std::fs::copy(&exe, &copy).ok()?;
    let _ = Command::new(&copy).arg("--from").arg(&folder).spawn();
    None
}

/// Once this process ends, deletes its temporary copy.
pub fn delete_self() {
    let Ok(exe) = std::env::current_exe() else { return };
    if !exe.starts_with(std::env::temp_dir()) {
        return;
    }
    let _ = Command::new("cmd")
        .raw_arg(format!(
            "/C ping -n 3 127.0.0.1 >nul & del \"{}\"",
            exe.display()
        ))
        .creation_flags(NO_WINDOW)
        .spawn();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn pack(files: &[(&str, &str)]) -> Vec<u8> {
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for (name, text) in files {
            zip.start_file(*name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(text.as_bytes()).unwrap();
        }
        zip.finish().unwrap().into_inner()
    }

    #[test]
    fn updating_drops_old_files_and_removing_keeps_the_users() {
        let temp = tempfile::tempdir().unwrap();
        let folder = temp.path().join("Alvuelo");
        unpack(&pack(&[("a.exe", "1"), ("res/old.txt", "x")]), &folder, &|_| {}).unwrap();
        unpack(&pack(&[("a.exe", "2"), ("res/new.txt", "y")]), &folder, &|_| {}).unwrap();
        assert_eq!(std::fs::read_to_string(folder.join("a.exe")).unwrap(), "2");
        assert!(!folder.join("res/old.txt").exists());

        std::fs::write(folder.join("mine.txt"), "keep").unwrap();
        remove_files(&folder);
        assert!(!folder.join("a.exe").exists() && !folder.join("res").exists());
        assert!(folder.join("mine.txt").exists());
    }

    #[test]
    fn a_list_cannot_point_outside() {
        let temp = tempfile::tempdir().unwrap();
        std::fs::write(temp.path().join(LIST), "ok.txt\n..\\up.txt\nC:\\x.txt\n").unwrap();
        assert_eq!(listed(temp.path()), ["ok.txt"]);
    }

    #[test]
    fn a_chosen_folder_gets_its_own_name() {
        assert_eq!(own_folder(Path::new(r"D:\")), Path::new(r"D:\Alvuelo"));
        assert_eq!(own_folder(Path::new(r"D:\alvuelo")), Path::new(r"D:\alvuelo"));
    }

    #[test]
    fn an_empty_installer_says_so() {
        let temp = tempfile::tempdir().unwrap();
        assert!(unpack(&pack(&[]), temp.path(), &|_| {}).is_err());
    }
}
