//! Ce que l'installateur demande à Windows, toujours pour cette personne seulement.
#![allow(unsafe_code, reason = "Windows ne se parle pas autrement")]

use std::{
    env,
    ffi::OsString,
    io,
    os::windows::ffi::OsStringExt,
    path::{Path, PathBuf},
    process,
    thread::sleep,
    time::Duration,
};

use messagerie_setup::Pack;
use windows::{
    Win32::{
        Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, WIN32_ERROR},
        Storage::FileSystem::GetDiskFreeSpaceExW,
        System::{
            Com::{
                CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
                CoTaskMemFree, IPersistFile,
            },
            Diagnostics::ToolHelp::{
                CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
                TH32CS_SNAPPROCESS,
            },
            LibraryLoader::{LOAD_LIBRARY_SEARCH_SYSTEM32, SetDefaultDllDirectories},
            Registry::{
                HKEY_CURRENT_USER, REG_DWORD, REG_SZ, RRF_RT_REG_DWORD, RegDeleteKeyValueW,
                RegDeleteTreeW, RegGetValueW, RegSetKeyValueW,
            },
            Threading::{
                CreateMutexW, OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
                QueryFullProcessImageNameW,
            },
        },
        UI::{
            Shell::{
                FOLDERID_LocalAppData, FOLDERID_Programs, FOLDERID_System,
                FOLDERID_UserProgramFiles, IShellLinkW, KF_FLAG_CREATE, SHGetKnownFolderPath,
                ShellLink,
            },
            WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow},
        },
    },
    core::{GUID, HSTRING, Interface, PWSTR},
};

/// « Applications installées », dans les réglages de Windows.
const ENTRY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Messagerie";
const ONCE: &str = r"Software\Microsoft\Windows\CurrentVersion\RunOnce";
const NAME: &str = "Messagerie";

fn folder(which: &GUID) -> io::Result<PathBuf> {
    // SAFETY : Windows rend un texte fini par zéro, à nous de le libérer.
    unsafe {
        let path = SHGetKnownFolderPath(which, KF_FLAG_CREATE, None)?;
        let found = OsString::from_wide(path.as_wide());
        CoTaskMemFree(Some(path.0 as _));
        Ok(found.into())
    }
}

/// Là où une personne installe ses apps sans demander à personne.
pub fn programs() -> io::Result<PathBuf> {
    folder(&FOLDERID_UserProgramFiles)
}

pub fn start_menu() -> io::Result<PathBuf> {
    folder(&FOLDERID_Programs)
}

pub fn local() -> io::Result<PathBuf> {
    folder(&FOLDERID_LocalAppData)
}

/// À appeler avant tout le reste. Lancé depuis Téléchargements, il ne doit rien prendre de ce qui
/// s'y trouve ; lancé depuis le dossier de l'app, il ne doit pas l'empêcher de bouger.
pub fn settle() {
    // SAFETY : rien à garder en vie.
    let _ = unsafe { SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32) };
    if let Ok(system) = folder(&FOLDERID_System) {
        let _ = env::set_current_dir(system);
    }
}

/// Tant que ce qui est rendu existe, un autre installateur n'obtient rien. Attend un peu : celui
/// qui a lancé celui-ci finit de se fermer.
pub fn alone(name: &str) -> Option<Owned> {
    for _ in 0..30 {
        if let Some(alone) = try_alone(name) {
            return Some(alone);
        }
        sleep(Duration::from_millis(100));
    }
    None
}

fn try_alone(name: &str) -> Option<Owned> {
    // SAFETY : `GetLastError` suit l'appel dont il parle.
    unsafe {
        let one = CreateMutexW(None, true, &HSTRING::from(name)).ok()?;
        let taken = GetLastError() == ERROR_ALREADY_EXISTS;
        let one = Owned(one);
        (!taken).then_some(one)
    }
}

pub struct Owned(HANDLE);

impl Drop for Owned {
    fn drop(&mut self) {
        // SAFETY : il est à nous, et personne d'autre ne le ferme.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

/// La place libre à cet endroit, en octets.
pub fn room(dir: &Path) -> io::Result<u64> {
    let mut free = 0;
    // SAFETY : `free` reste là pendant l'appel.
    unsafe { GetDiskFreeSpaceExW(&HSTRING::from(dir), Some(&mut free), None, None)? };
    Ok(free)
}

/// Un programme de ce dossier tourne, autre que celui-ci.
pub fn running(dir: &Path) -> bool {
    // SAFETY : `entry` et `path` ont la taille annoncée, et chaque poignée est refermée.
    unsafe {
        let Ok(all) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return false };
        let all = Owned(all);
        let mut entry =
            PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(all.0, &mut entry).is_ok();
        while more {
            if entry.th32ProcessID != process::id()
                && program(entry.th32ProcessID).is_some_and(|path| within(&path, dir))
            {
                return true;
            }
            more = Process32NextW(all.0, &mut entry).is_ok();
        }
        false
    }
}

/// Windows ne distingue pas les majuscules.
fn within(path: &Path, dir: &Path) -> bool {
    let low = |path: &Path| PathBuf::from(path.to_string_lossy().to_lowercase());
    low(path).starts_with(low(dir))
}

fn program(id: u32) -> Option<PathBuf> {
    let mut path = [0; 1024];
    let mut length = path.len() as u32;
    // SAFETY : `length` dit la taille de `path`, puis ce qui en est écrit.
    unsafe {
        let one = Owned(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, id).ok()?);
        QueryFullProcessImageNameW(
            one.0,
            PROCESS_NAME_WIN32,
            PWSTR(path.as_mut_ptr()),
            &mut length,
        )
        .ok()?;
    }
    Some(OsString::from_wide(&path[..length as usize]).into())
}

/// La prochaine fenêtre à s'ouvrir peut passer devant.
pub fn let_forward() {
    // SAFETY : rien à garder en vie.
    let _ = unsafe { AllowSetForegroundWindow(ASFW_ANY) };
}

fn done(answer: WIN32_ERROR) -> io::Result<()> {
    answer.ok().map_err(io::Error::from)
}

fn write(key: &str, name: &str, value: &str) -> io::Result<()> {
    let value: Vec<u16> = value.encode_utf16().chain([0]).collect();
    let (key, name) = (HSTRING::from(key), HSTRING::from(name));
    // SAFETY : la taille est celle du texte, zéro final compris.
    done(unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            &key,
            &name,
            REG_SZ.0,
            Some(value.as_ptr().cast()),
            size_of_val(&value[..]) as u32,
        )
    })
}

fn count(key: &str, name: &str, value: u32) -> io::Result<()> {
    let (key, name) = (HSTRING::from(key), HSTRING::from(name));
    // SAFETY : quatre octets, ceux de `value`.
    done(unsafe {
        let value = (&raw const value).cast();
        RegSetKeyValueW(HKEY_CURRENT_USER, &key, &name, REG_DWORD.0, Some(value), 4)
    })
}

/// La version installée.
pub fn installed() -> Option<u32> {
    let (mut version, mut size) = (0_u32, 4);
    let (key, name) = (HSTRING::from(ENTRY), HSTRING::from("Version"));
    // SAFETY : `size` dit la taille de `version`.
    let answer = unsafe {
        let value = (&raw mut version).cast();
        RegGetValueW(
            HKEY_CURRENT_USER,
            &key,
            &name,
            RRF_RT_REG_DWORD,
            None,
            Some(value),
            Some(&mut size),
        )
    };
    answer.is_ok().then_some(version)
}

/// Inscrit l'app dans « Applications installées ».
pub fn register(dir: &Path, app: &Path, remover: &Path, pack: &Pack) -> io::Result<()> {
    write(ENTRY, "DisplayName", NAME)?;
    write(ENTRY, "DisplayVersion", &format!("1.0.{}", pack.version))?;
    write(ENTRY, "Publisher", "Arthur")?;
    write(ENTRY, "DisplayIcon", &app.to_string_lossy())?;
    write(ENTRY, "InstallLocation", &dir.to_string_lossy())?;
    let remove = format!("\"{}\" --desinstaller", remover.display());
    write(ENTRY, "UninstallString", &remove)?;
    count(ENTRY, "EstimatedSize", (pack.size >> 10) as u32)?;
    count(ENTRY, "NoModify", 1)?;
    count(ENTRY, "NoRepair", 1)?;
    // En dernier : c'est elle qui dit que tout est là.
    count(ENTRY, "Version", pack.version)
}

pub fn unregister() {
    // SAFETY : au pire, il n'y a rien à effacer.
    let _ = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(ENTRY)) };
}

/// Ce que Windows lancera à sa prochaine ouverture. `None` : plus rien.
pub fn once(program: Option<&Path>) -> io::Result<()> {
    if let Some(program) = program {
        return write(ONCE, NAME, &format!("\"{}\" --reprendre", program.display()));
    }
    let (key, name) = (HSTRING::from(ONCE), HSTRING::from(NAME));
    // SAFETY : au pire, il n'y a rien à effacer.
    let _ = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, &key, &name) };
    Ok(())
}

/// Met l'app dans le menu Démarrer.
pub fn shortcut(place: &Path, app: &Path) -> io::Result<()> {
    // SAFETY : Windows garde lui-même ce qu'il crée ici.
    unsafe {
        // Déjà fait sur ce fil : rien ne change.
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        link.SetPath(&HSTRING::from(app))?;
        if let Some(dir) = app.parent() {
            link.SetWorkingDirectory(&HSTRING::from(dir))?;
        }
        link.cast::<IPersistFile>()?.Save(&HSTRING::from(place), true)?;
    }
    Ok(())
}
