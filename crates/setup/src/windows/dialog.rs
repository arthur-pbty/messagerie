//! Les fenêtres toutes faites de Windows : elles suivent d'elles-mêmes le Narrateur, le
//! contraste et la taille des textes.
#![allow(unsafe_code, reason = "Windows ne se parle pas autrement")]

use std::{
    cell::Cell,
    sync::atomic::{AtomicBool, AtomicIsize, Ordering},
    thread,
    time::Duration,
};

use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, S_FALSE, S_OK, WPARAM},
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Controls::{
                TASKDIALOG_BUTTON, TASKDIALOG_FLAGS, TASKDIALOG_NOTIFICATIONS, TASKDIALOGCONFIG,
                TASKDIALOGCONFIG_0, TDF_ALLOW_DIALOG_CANCELLATION, TDF_SHOW_PROGRESS_BAR,
                TDF_SIZE_TO_CONTENT, TDM_CLICK_BUTTON, TDM_ENABLE_BUTTON, TDM_SET_PROGRESS_BAR_POS,
                TDN_BUTTON_CLICKED, TDN_CREATED, TaskDialogIndirect,
            },
            WindowsAndMessaging::{IDCANCEL, IDOK, PostMessageW, SetForegroundWindow},
        },
    },
    core::{BOOL, HRESULT, HSTRING, PCWSTR},
};

use super::YES;

const DONE: i32 = 101;
const STOP: i32 = IDCANCEL.0;

pub struct Ask<'a> {
    pub title: &'a str,
    pub text: &'a str,
    pub yes: &'a str,
    pub no: &'a str,
    /// Une case à cocher, vide au départ.
    pub check: Option<&'a str>,
}

impl Ask<'_> {
    /// La réponse, et la case.
    pub fn ask(&self) -> (bool, bool) {
        let shown = Shown {
            title: self.title,
            text: self.text,
            buttons: &[(YES, self.yes), (IDCANCEL.0, self.no)],
            check: self.check,
            flags: TDF_ALLOW_DIALOG_CANCELLATION,
            working: None,
        };
        let (button, checked) = shown.show();
        (button == YES, checked)
    }
}

pub fn tell(title: &str, text: &str) {
    let flags = TDF_ALLOW_DIALOG_CANCELLATION;
    let buttons = &[(IDOK.0, "Fermer")];
    Shown { title, text, buttons, check: None, flags, working: None }.show();
}

/// Où en est le travail, vu par lui.
#[derive(Default)]
pub struct Progress {
    window: AtomicIsize,
    stopped: AtomicBool,
}

impl Progress {
    /// Rend `false` si la personne a changé d'avis.
    pub fn tell(&self, done: f64) -> bool {
        self.post(TDM_SET_PROGRESS_BAR_POS.0 as u32, (done * 100.0) as usize);
        !self.is_stopped()
    }

    /// À partir d'ici, on ne revient plus en arrière. Rend `false` si la personne vient de
    /// changer d'avis.
    pub fn commit(&self) -> bool {
        self.post(TDM_ENABLE_BUTTON.0 as u32, STOP as usize);
        !self.is_stopped()
    }

    pub fn is_stopped(&self) -> bool {
        self.stopped.load(Ordering::SeqCst)
    }

    fn post(&self, message: u32, what: usize) {
        let window = HWND(self.window.load(Ordering::SeqCst) as *mut _);
        if !window.is_invalid() {
            // SAFETY : au pire, la fenêtre n'existe plus, et Windows refuse.
            let _ = unsafe { PostMessageW(Some(window), message, WPARAM(what), LPARAM(0)) };
        }
    }
}

/// Fait ce travail derrière une fenêtre qui en montre l'avancée.
pub fn progress<R: Send>(title: &str, work: impl FnOnce(&Progress) -> R + Send) -> R {
    let (progress, ready) = (Progress::default(), AtomicBool::new(false));
    thread::scope(|scope| {
        let (told, over) = (&progress, &ready);
        let done = scope.spawn(move || {
            // La fenêtre d'abord : elle doit pouvoir se fermer à la fin.
            while !over.load(Ordering::SeqCst) {
                thread::sleep(Duration::from_millis(5));
            }
            let done = work(told);
            told.post(TDM_CLICK_BUTTON.0 as u32, DONE as usize);
            done
        });
        let shown = Shown {
            title,
            text: "",
            buttons: &[(STOP, "Annuler")],
            check: None,
            flags: TDF_ALLOW_DIALOG_CANCELLATION | TDF_SHOW_PROGRESS_BAR,
            working: Some((told, over)),
        };
        shown.show();
        // Elle n'a pas pu s'ouvrir : le travail se fait quand même.
        over.store(true, Ordering::SeqCst);
        match done.join() {
            Ok(done) => done,
            Err(broken) => std::panic::resume_unwind(broken),
        }
    })
}

struct Shown<'a> {
    title: &'a str,
    text: &'a str,
    buttons: &'a [(i32, &'a str)],
    check: Option<&'a str>,
    flags: TASKDIALOG_FLAGS,
    working: Option<(&'a Progress, &'a AtomicBool)>,
}

impl Shown<'_> {
    fn show(&self) -> (i32, bool) {
        let texts: Vec<HSTRING> = self.buttons.iter().map(|(_, text)| (*text).into()).collect();
        let buttons: Vec<TASKDIALOG_BUTTON> = self
            .buttons
            .iter()
            .zip(&texts)
            .map(|((id, _), text)| TASKDIALOG_BUTTON {
                nButtonID: *id,
                pszButtonText: PCWSTR(text.as_ptr()),
            })
            .collect();
        let name = HSTRING::from("Messagerie");
        let (title, text) = (HSTRING::from(self.title), HSTRING::from(self.text));
        let check = self.check.map(HSTRING::from);
        let config = TASKDIALOGCONFIG {
            cbSize: size_of::<TASKDIALOGCONFIG>() as u32,
            // SAFETY : sans nom, c'est ce programme.
            hInstance: unsafe { GetModuleHandleW(None) }.unwrap_or_default().into(),
            dwFlags: self.flags | TDF_SIZE_TO_CONTENT,
            pszWindowTitle: PCWSTR(name.as_ptr()),
            // L'icône numéro 1 de ce programme.
            Anonymous1: TASKDIALOGCONFIG_0 { pszMainIcon: PCWSTR(1 as _) },
            pszMainInstruction: PCWSTR(title.as_ptr()),
            pszContent: PCWSTR(text.as_ptr()),
            cButtons: buttons.len() as u32,
            pButtons: buttons.as_ptr(),
            pszVerificationText: check.as_ref().map_or(PCWSTR::null(), |one| PCWSTR(one.as_ptr())),
            pfCallback: Some(heard),
            lpCallbackData: &raw const *self as isize,
            ..Default::default()
        };
        let (mut button, mut checked) = (IDCANCEL.0, BOOL(0));
        // SAFETY : tout ce que montre `config` vit jusqu'à la fermeture de la fenêtre.
        let _ = unsafe { TaskDialogIndirect(&config, Some(&mut button), None, Some(&mut checked)) };
        (button, checked.as_bool())
    }
}

thread_local! {
    /// Une fenêtre s'ouvre devant, une fois.
    static FIRST: Cell<bool> = const { Cell::new(true) };
}

unsafe extern "system" fn heard(
    window: HWND,
    message: u32,
    what: WPARAM,
    _: LPARAM,
    shown: isize,
) -> HRESULT {
    // SAFETY : `show` attend la fermeture de la fenêtre, et garde ce qu'il a donné.
    let shown = unsafe { &*(shown as *const Shown<'_>) };
    match TASKDIALOG_NOTIFICATIONS(message as i32) {
        TDN_CREATED => {
            if FIRST.replace(false) {
                // SAFETY : cette fenêtre vient d'être créée.
                let _ = unsafe { SetForegroundWindow(window) };
            }
            if let Some((progress, ready)) = shown.working {
                progress.window.store(window.0 as isize, Ordering::SeqCst);
                ready.store(true, Ordering::SeqCst);
            }
        }
        // Annuler n'arrête pas tout d'un coup : le travail se range, puis ferme la fenêtre.
        TDN_BUTTON_CLICKED if what.0 != DONE as usize => {
            if let Some((progress, _)) = shown.working {
                progress.stopped.store(true, Ordering::SeqCst);
                return S_FALSE;
            }
        }
        _ => {}
    }
    S_OK
}
