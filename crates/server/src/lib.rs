//! Serveur : ne garde que des identifiants et des blocs chiffrés.
#![forbid(unsafe_code)]

mod amend;
mod app;
mod arrivals;
mod auth;
mod cleanup;
mod clock;
mod config;
mod conversations;
mod db;
mod error;
mod expire;
mod expiring;
mod files;
mod journal;
mod limits;
mod push;
mod relay;
mod routes;
mod scheduled;
mod signals;
mod waits;
mod web;

pub use app::{App, app};
pub use clock::{Clock, SystemClock};
pub use config::{Config, Proxy, RelaySettings};
pub use push::{Courier, Https, Push};
