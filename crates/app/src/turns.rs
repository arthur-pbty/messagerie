//! Les trois façons de demander quelque chose au noyau, qui ne fait qu'une chose à la fois.

/// Refait ce travail tant qu'il a été coupé, après ce qui attendait.
macro_rules! repeat {
    ($inside:expr, $core:ident => $work:expr) => {{
        let inside: &crate::engine::Inside = $inside;
        loop {
            let mut $core = inside.core.lock().await;
            inside.cutter.allow();
            let done = $work.await;
            let cut = inside.cutter.forbid();
            if cut && matches!(done, Err(messagerie_core::Error::Network)) {
                continue;
            }
            break inside.answer(&$core, done);
        }
    }};
}

/// Ce que le noyau fait une seule fois : le refaire donnerait autre chose.
macro_rules! once {
    ($inside:expr, $core:ident => $work:expr) => {{
        let inside: &crate::engine::Inside = $inside;
        let mut $core = inside.core.lock().await;
        let done = $work.await;
        inside.answer(&$core, done)
    }};
}

/// Ce qui se passe du réseau n'a pas à l'attendre : un message pas encore enregistré
/// est perdu si l'app se ferme.
macro_rules! soon {
    ($inside:expr, $core:ident => $work:expr) => {{
        let inside: &crate::engine::Inside = $inside;
        let mut $core = inside.soon().await;
        let done = $work.await;
        inside.answer(&$core, done)
    }};
}
