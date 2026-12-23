//! Serveur : ne garde que des identifiants et des blocs chiffrés.
#![forbid(unsafe_code)]

mod app;
mod auth;
mod clock;
mod config;
mod conversations;
mod db;
mod error;
mod expiring;
mod limits;
mod routes;
mod web;

pub use app::app;
pub use clock::{Clock, SystemClock};
pub use config::Config;
