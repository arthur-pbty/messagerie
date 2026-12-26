use std::{cell::RefCell, rc::Rc};

use messagerie_linux::{privacy::Privacy, session::Session};

use crate::computer::{Computer, PASSWORD, World, on_screen};

const DAY: u32 = 86_400;

fn presence(one: &Privacy) -> Option<bool> {
    one.known.get().map(|known| known.presence)
}

fn kept(one: &Privacy) -> Option<u32> {
    one.known.get().and_then(|known| known.keep)
}

async fn log_out(pc: &Computer) {
    let session: &Session = &pc.session;
    let out = session.attempt(async |engine| engine.logout().await);
    session.leaving(out).await.unwrap();
}

#[test]
fn what_is_chosen_here_is_seen_elsewhere() {
    on_screen(async {
        let world = World::new();
        let (pc, other) = (world.computer(), world.computer());
        let account = pc.sign_up("Léa").await;
        other.ready().await;
        let login = async |engine: std::sync::Arc<messagerie_app::Engine>| {
            engine.login(account.id.clone(), PASSWORD.to_owned()).await
        };
        other.session.attempt(login).await.unwrap();
        let (here, there) = (Privacy::new(&pc.session), Privacy::new(&other.session));
        here.read().await;
        assert_eq!((presence(&here), kept(&here), here.failure.get()), (Some(true), None, None));
        assert!(!here.shortens());
        let storage = here.storage.get().unwrap();
        assert!(storage.used == 0 && storage.limit > 0);

        here.show(false).await;
        there.read().await;
        assert_eq!(presence(&there), Some(false));

        // Plus court : on prévient. Le même, ou plus long : non.
        here.choose(Some(7 * DAY));
        assert!(here.shortens());
        here.apply().await.unwrap();
        assert_eq!((kept(&here), here.saved.get(), here.shortens()), (Some(7 * DAY), true, false));
        here.choose(Some(DAY));
        assert!(here.shortens() && !here.saved.get());
        here.choose(Some(30 * DAY));
        assert!(!here.shortens());
        here.choose(None);
        assert!(!here.shortens());

        // Relu, un choix en cours reste ; sinon, celui de l'autre appareil arrive.
        here.read().await;
        assert_eq!((here.keep.get(), kept(&here)), (None, Some(7 * DAY)));
        there.read().await;
        assert_eq!((there.keep.get(), kept(&there)), (Some(7 * DAY), Some(7 * DAY)));

        // Entre-temps, l'autre appareil garde tout : 30 jours, plus long tout à l'heure,
        // efface maintenant.
        here.choose(Some(30 * DAY));
        there.choose(None);
        there.apply().await.unwrap();
        assert!(!here.shortens());
        here.check().await.unwrap();
        assert_eq!((here.shortens(), here.keep.get()), (true, Some(30 * DAY)));
    });
}

#[test]
fn the_last_choice_wins() {
    on_screen(async {
        let pc = World::new().computer();
        pc.sign_up("Léa").await;
        let privacy = Privacy::new(&pc.session);
        privacy.read().await;
        // Relu pendant que le choix part : la réponse d'avant ne le défait pas.
        let seen = Rc::new(RefCell::new(Vec::new()));
        privacy.known.watch(&seen, |seen, known| seen.borrow_mut().push(known.unwrap().presence));
        tokio::join!(privacy.read(), privacy.show(false), privacy.read());
        assert_eq!(*seen.borrow(), [false]);
        tokio::join!(privacy.show(true), privacy.show(false), privacy.show(true));
        assert_eq!(presence(&privacy), Some(true));
        let again = Privacy::new(&pc.session);
        again.read().await;
        assert_eq!(presence(&again), Some(true));

        // Refusés l'un après l'autre : comme sur le serveur.
        log_out(&pc).await;
        tokio::join!(privacy.show(false), privacy.show(true));
        assert_eq!(presence(&privacy), Some(true));
        assert!(privacy.failure.get().is_some());
        tokio::join!(privacy.show(false), privacy.show(true), privacy.show(false));
        assert_eq!(presence(&privacy), Some(true));
    });
}

#[test]
fn what_is_refused_comes_back() {
    on_screen(async {
        let pc = World::new().computer();
        pc.ready().await;
        let privacy = Privacy::new(&pc.session);
        privacy.read().await;
        assert!(privacy.known.get().is_none() && privacy.failure.get().is_some());

        pc.sign_up("Léa").await;
        privacy.read().await;
        assert_eq!(privacy.failure.get(), None);
        log_out(&pc).await;
        privacy.show(false).await;
        assert_eq!(presence(&privacy), Some(true));
        assert!(privacy.failure.get().is_some());
        privacy.choose(Some(DAY));
        // On ne sait plus ce qu'il effacerait : on ne le propose pas.
        assert!(privacy.check().await.is_err());
        assert!(privacy.apply().await.is_err());
        assert_eq!((kept(&privacy), privacy.saved.get()), (None, false));
        // Ce qu'on savait reste à l'écran.
        privacy.read().await;
        assert_eq!(presence(&privacy), Some(true));
    });
}
