use std::{cell::RefCell, rc::Rc, time::Duration};

use messagerie_app::Failure;
use messagerie_linux::{
    form::{Entry, Form},
    words::{self, Asked},
};

use crate::computer::{World, on_screen, pause};

fn refused(code: &str) -> Result<(), Failure> {
    Err(Failure::Refused { code: code.to_owned() })
}

#[test]
fn each_error_goes_under_its_field() {
    on_screen(async {
        let pc = World::new().computer();
        pc.ready().await;
        let shown = async |asked, code: &'static str| {
            let form = Form::new(&pc.session, asked);
            assert!(!form.submit(async move |_| refused(code)).await);
            form.error.get().unwrap()
        };
        for (code, entry) in [
            ("invalid_name", Entry::Name),
            ("invalid_account_id", Entry::Id),
            ("invalid_recovery_code", Entry::Code),
            ("password_too_short", Entry::Password),
            ("network", Entry::Whole),
        ] {
            assert_eq!(shown(Asked::Other, code).await, (entry, words::error(code, Asked::Other)));
        }
        let wrong = "invalid_credentials";
        let password = (Entry::Password, words::ERROR_CREDENTIALS_PASSWORD);
        assert_eq!(shown(Asked::Password, wrong).await, password);
        // On ne sait pas lequel des deux est faux : l'erreur est celle du formulaire.
        let login = (Entry::Whole, words::ERROR_CREDENTIALS_LOGIN);
        assert_eq!(shown(Asked::Login, wrong).await, login);
    });
}

#[test]
fn a_new_try_forgets_the_error() {
    on_screen(async {
        let pc = World::new().computer();
        pc.ready().await;
        let form = Form::new(&pc.session, Asked::Other);
        assert!(!form.submit(async |_| refused("invalid_name")).await);
        pc.session.notice.set(Some("Ancienne nouvelle".into()));
        let seen = Rc::new(RefCell::new(Vec::new()));
        form.error.watch(&seen, |seen, error| seen.borrow_mut().push(error.is_some()));
        // La même erreur doit se faire entendre une seconde fois.
        assert!(!form.submit(async |_| refused("invalid_name")).await);
        assert_eq!(*seen.borrow(), [false, true]);
        assert_eq!(pc.session.notice.get(), None);
        assert!(form.submit(async |_| Ok(())).await);
        assert_eq!(form.error.get(), None);
    });
}

#[test]
fn only_one_at_a_time() {
    on_screen(async {
        let pc = World::new().computer();
        pc.ready().await;
        let form = Form::new(&pc.session, Asked::Other);
        let slow = form.submit(async |_| {
            pause(Duration::from_millis(100)).await;
            Ok(())
        });
        let hasty = async {
            pause(Duration::from_millis(20)).await;
            assert!(pc.session.busy.get());
            assert!(!form.submit(async |_| refused("server")).await);
            assert_eq!(form.error.get(), None);
        };
        assert!(tokio::join!(slow, hasty).0);
        assert!(!pc.session.busy.get());
    });
}
