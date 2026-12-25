//! Réglages, lus dans les variables d'environnement.

use std::{
    fmt,
    net::{IpAddr, SocketAddr},
    path::PathBuf,
};

#[derive(Debug)]
pub struct Config {
    pub data_dir: PathBuf,
    pub listen: SocketAddr,
    pub web_dir: Option<PathBuf>,
    pub proxy: Proxy,
    /// La place que les fichiers d'un compte peuvent prendre.
    pub account_bytes: u64,
    /// La place que les fichiers laissent toujours libre sur le disque : sans elle, plus
    /// personne ne pourrait ni écrire, ni se connecter.
    pub reserve_bytes: u64,
    /// Sans relais, deux personnes derrière certains réseaux ne s'entendront pas.
    pub relay: Option<RelaySettings>,
    /// L'adresse publique du site, donnée aux services de notification. Sans elle, les
    /// apps fermées ne sont pas prévenues.
    pub site: Option<String>,
}

/// Qui est cru quand il annonce l'adresse d'un visiteur, dans `X-Forwarded-For`. Tout
/// autre pourrait s'en inventer une.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Proxy {
    #[default]
    None,
    /// Seulement si personne d'autre ne peut joindre ce serveur.
    Anyone,
    At(IpAddr),
}

#[derive(Clone)]
pub struct RelaySettings {
    pub urls: Vec<String>,
    /// Le `static-auth-secret` de coturn.
    pub secret: String,
}

impl fmt::Debug for RelaySettings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RelaySettings").field("urls", &self.urls).finish_non_exhaustive()
    }
}

const ACCOUNT_BYTES: u64 = 5 * 1024 * 1024 * 1024;
const RESERVE_BYTES: u64 = 2 * 1024 * 1024 * 1024;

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
        let proxy = match variable("MESSAGERIE_TRUST_PROXY").as_deref() {
            None | Some("non") => Proxy::None,
            Some("oui") => Proxy::Anyone,
            Some(address) => Proxy::At(address.parse().map_err(|_| {
                format!("MESSAGERIE_TRUST_PROXY vaut non, oui ou une adresse IP, pas « {address} »")
            })?),
        };
        let web_dir = variable("MESSAGERIE_WEB_DIR").map(PathBuf::from);
        let bytes = |name: &str, usual| match variable(name) {
            None => Ok(usual),
            Some(bytes) => {
                bytes.parse().map_err(|_| format!("{name} est un nombre d'octets, pas « {bytes} »"))
            }
        };
        let account_bytes = bytes("MESSAGERIE_ACCOUNT_BYTES", ACCOUNT_BYTES)?;
        let reserve_bytes = bytes("MESSAGERIE_RESERVE_BYTES", RESERVE_BYTES)?;
        let relay = read_relay(variable("MESSAGERIE_RELAY"), variable("MESSAGERIE_RELAY_SECRET"))?;
        let site = variable("MESSAGERIE_SITE").map(|site| site.trim_end_matches('/').to_owned());
        if let Some(site) = site.as_ref().filter(|site| !site.starts_with("https://")) {
            return Err(format!("MESSAGERIE_SITE commence par https://, pas « {site} »"));
        }
        Ok(Self { data_dir, listen, web_dir, proxy, account_bytes, reserve_bytes, relay, site })
    }
}

fn read_relay(
    urls: Option<String>,
    secret: Option<String>,
) -> Result<Option<RelaySettings>, String> {
    let (urls, secret) = match (urls, secret.filter(|secret| !secret.is_empty())) {
        (None, None) => return Ok(None),
        (Some(urls), Some(secret)) => (urls, secret),
        (Some(_), None) => return Err("MESSAGERIE_RELAY_SECRET manque au relais".to_owned()),
        (None, Some(_)) => return Err("MESSAGERIE_RELAY manque : l'adresse du relais".to_owned()),
    };
    let urls: Vec<_> = urls.split(',').map(|url| url.trim().to_owned()).collect();
    if let Some(url) =
        urls.iter().find(|url| !url.starts_with("turn:") && !url.starts_with("turns:"))
    {
        return Err(format!(
            "MESSAGERIE_RELAY : une adresse commence par turn: ou turns:, pas « {url} »"
        ));
    }
    Ok(Some(RelaySettings { urls, secret }))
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
        assert_eq!(config.proxy, Proxy::None);
        assert_eq!(config.account_bytes, 5 * 1024 * 1024 * 1024);
        assert!(config.relay.is_none());
        assert_eq!(config.site, None);
    }

    #[test]
    fn the_site_address_is_public() {
        let read = |site| read(&[("MESSAGERIE_DATA", "/srv"), ("MESSAGERIE_SITE", site)]);
        let site = read("https://messagerie.example/").unwrap().site;
        assert_eq!(site.as_deref(), Some("https://messagerie.example"));
        assert!(read("messagerie.example").unwrap_err().contains("MESSAGERIE_SITE"));
    }

    #[test]
    fn everything_can_be_changed() {
        let config = read(&[
            ("MESSAGERIE_DATA", "data"),
            ("MESSAGERIE_LISTEN", "[::1]:9000"),
            ("MESSAGERIE_WEB_DIR", "web/dist"),
            ("MESSAGERIE_TRUST_PROXY", "192.0.2.4"),
            ("MESSAGERIE_RESERVE_BYTES", "5"),
            ("MESSAGERIE_ACCOUNT_BYTES", "1000000"),
            ("MESSAGERIE_RELAY", "turn:a:3478, turns:a:5349"),
            ("MESSAGERIE_RELAY_SECRET", "chut"),
        ])
        .unwrap();
        assert_eq!(config.listen.to_string(), "[::1]:9000");
        assert_eq!(config.web_dir.as_deref().unwrap(), Path::new("web/dist"));
        assert_eq!(config.proxy, Proxy::At("192.0.2.4".parse().unwrap()));
        assert_eq!(config.reserve_bytes, 5);
        assert_eq!(config.account_bytes, 1_000_000);
        assert!(!format!("{config:?}").contains("chut"));
        let relay = config.relay.unwrap();
        assert_eq!((relay.urls.len(), relay.urls[1].as_str()), (2, "turns:a:5349"));
        assert_eq!(relay.secret, "chut");
    }

    #[test]
    fn a_mistake_names_the_setting_to_fix() {
        let data = ("MESSAGERIE_DATA", "data");
        for (variables, culprit) in [
            (vec![], "MESSAGERIE_DATA"),
            (vec![data, ("MESSAGERIE_LISTEN", "8080")], "MESSAGERIE_LISTEN"),
            (vec![data, ("MESSAGERIE_TRUST_PROXY", "peut-être")], "MESSAGERIE_TRUST_PROXY"),
            (vec![data, ("MESSAGERIE_ACCOUNT_BYTES", "5 Go")], "MESSAGERIE_ACCOUNT_BYTES"),
            (vec![data, ("MESSAGERIE_RELAY", "turn:a")], "MESSAGERIE_RELAY_SECRET"),
            (vec![data, ("MESSAGERIE_RELAY_SECRET", "chut")], "MESSAGERIE_RELAY manque"),
            (
                vec![data, ("MESSAGERIE_RELAY", "a:3478"), ("MESSAGERIE_RELAY_SECRET", "chut")],
                "MESSAGERIE_RELAY :",
            ),
        ] {
            let message = read(&variables).unwrap_err();
            assert!(message.contains(culprit), "{message}");
        }
    }
}
