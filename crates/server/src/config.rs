//! Réglages, lus dans les variables d'environnement.

use std::{net::SocketAddr, path::PathBuf};

#[derive(Debug)]
pub struct Config {
    pub data_dir: PathBuf,
    pub listen: SocketAddr,
    pub web_dir: Option<PathBuf>,
    /// À activer seulement derrière un proxy : sinon, n'importe qui peut
    /// s'inventer une adresse avec l'en-tête `X-Forwarded-For`.
    pub trust_proxy: bool,
    /// La place que les fichiers d'un compte peuvent prendre.
    pub account_bytes: u64,
}

const ACCOUNT_BYTES: u64 = 5 * 1024 * 1024 * 1024;

impl Config {
    pub fn from_env() -> Result<Self, String> {
        Self::read(|name| std::env::var(name).ok())
    }

    fn read(variable: impl Fn(&str) -> Option<String>) -> Result<Self, String> {
        let data_dir = variable("MESSAGERIE_DATA")
            .ok_or("MESSAGERIE_DATA doit indiquer le dossier des données")?
            .into();
        let listen = variable("MESSAGERIE_LISTEN").unwrap_or_else(|| "127.0.0.1:8080".to_owned());
        let listen = listen.parse().map_err(|_| {
            format!("MESSAGERIE_LISTEN doit ressembler à 127.0.0.1:8080, pas à « {listen} »")
        })?;
        let trust_proxy = match variable("MESSAGERIE_TRUST_PROXY").as_deref() {
            None | Some("non") => false,
            Some("oui") => true,
            Some(other) => {
                return Err(format!("MESSAGERIE_TRUST_PROXY vaut oui ou non, pas « {other} »"));
            }
        };
        let web_dir = variable("MESSAGERIE_WEB_DIR").map(PathBuf::from);
        let account_bytes = match variable("MESSAGERIE_ACCOUNT_BYTES") {
            None => ACCOUNT_BYTES,
            Some(bytes) => bytes.parse().map_err(|_| {
                format!("MESSAGERIE_ACCOUNT_BYTES est un nombre d'octets, pas « {bytes} »")
            })?,
        };
        Ok(Self { data_dir, listen, web_dir, trust_proxy, account_bytes })
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    fn read(variables: &[(&str, &str)]) -> Result<Config, String> {
        Config::read(|name| {
            let found = variables.iter().find(|(known, _)| *known == name);
            found.map(|(_, value)| (*value).to_owned())
        })
    }

    #[test]
    fn only_the_data_directory_is_required() {
        let config = read(&[("MESSAGERIE_DATA", "/srv/messagerie")]).unwrap();
        assert_eq!(config.data_dir, Path::new("/srv/messagerie"));
        assert_eq!(config.listen.to_string(), "127.0.0.1:8080");
        assert_eq!(config.web_dir, None);
        assert!(!config.trust_proxy);
        assert_eq!(config.account_bytes, 5 * 1024 * 1024 * 1024);
    }

    #[test]
    fn everything_can_be_changed() {
        let config = read(&[
            ("MESSAGERIE_DATA", "data"),
            ("MESSAGERIE_LISTEN", "[::1]:9000"),
            ("MESSAGERIE_WEB_DIR", "web/dist"),
            ("MESSAGERIE_TRUST_PROXY", "oui"),
            ("MESSAGERIE_ACCOUNT_BYTES", "1000000"),
        ])
        .unwrap();
        assert_eq!(config.listen.to_string(), "[::1]:9000");
        assert_eq!(config.web_dir.unwrap(), Path::new("web/dist"));
        assert!(config.trust_proxy);
        assert_eq!(config.account_bytes, 1_000_000);
    }

    #[test]
    fn a_mistake_names_the_setting_to_fix() {
        let data = ("MESSAGERIE_DATA", "data");
        for (variables, culprit) in [
            (vec![], "MESSAGERIE_DATA"),
            (vec![data, ("MESSAGERIE_LISTEN", "8080")], "MESSAGERIE_LISTEN"),
            (vec![data, ("MESSAGERIE_TRUST_PROXY", "peut-être")], "MESSAGERIE_TRUST_PROXY"),
            (vec![data, ("MESSAGERIE_ACCOUNT_BYTES", "5 Go")], "MESSAGERIE_ACCOUNT_BYTES"),
        ] {
            let message = read(&variables).unwrap_err();
            assert!(message.contains(culprit), "{message}");
        }
    }
}
