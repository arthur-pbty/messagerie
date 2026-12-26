//! Le vrai programme, dans un bureau à part. Voir `linux/run.sh`.
#![allow(clippy::unwrap_used, reason = "un essai qui échoue ici doit le dire")]

mod account;
mod desk;
mod opening;
#[path = "../../../crates/app/tests/support/mod.rs"]
mod support;

use std::sync::LazyLock;

use support::Server;
use tempfile::TempDir;
use tokio::runtime::Runtime;

static SERVERS: LazyLock<Runtime> = LazyLock::new(|| Runtime::new().unwrap());

/// Un serveur neuf, et un ordinateur neuf devant.
fn alone() -> (Server, desk::Desk) {
    let server = SERVERS.block_on(Server::start());
    let desk = desk::Desk::with(TempDir::new().unwrap(), &server.url());
    (server, desk)
}
