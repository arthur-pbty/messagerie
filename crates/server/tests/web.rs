//! Le site, livré par le serveur.
#![allow(clippy::unwrap_used, reason = "un test qui échoue doit s'arrêter")]

mod support;

use std::sync::Arc;

use axum::{
    body::{Body, to_bytes},
    http::{HeaderMap, Method, Request, StatusCode, header},
};
use messagerie_server::{Config, Https, Proxy, SystemClock, app};
use support::{Journal, TestServer, code};
use tower::ServiceExt;

const PAGE: &str = "<!doctype html><title>Messagerie</title>";
const SCRIPT: &str = "console.log('bonjour')";
const COMPRESSED: &str = "le même script, en Brotli";

const SITE: [(&str, &str); 8] = [
    ("index.html", PAGE),
    ("favicon.svg", "<svg/>"),
    ("assets/app-Dk3f.js", SCRIPT),
    ("assets/app-Dk3f.js.br", COMPRESSED),
    ("assets/core-9aBc.wasm", "wasm"),
    ("android/messagerie.apk", "l'app"),
    ("windows/Messagerie-installer.exe", "l'installateur"),
    (".well-known/assetlinks.json", "[]"),
];

struct Answer {
    status: StatusCode,
    headers: HeaderMap,
    body: Vec<u8>,
}

impl Answer {
    fn header(&self, name: &str) -> &str {
        self.headers.get(name).map_or("", |value| value.to_str().unwrap())
    }
}

async fn ask(server: &TestServer, request: Request<Body>) -> Answer {
    let response = server.seen_from("203.0.113.7").oneshot(request).await.unwrap();
    let (parts, body) = response.into_parts();
    let body = to_bytes(body, usize::MAX).await.unwrap().to_vec();
    Answer { status: parts.status, headers: parts.headers, body }
}

async fn get(server: &TestServer, path: &str) -> Answer {
    ask(server, Request::get(path).body(Body::empty()).unwrap()).await
}

#[tokio::test]
async fn every_response_has_the_security_headers() {
    let expected = [
        (
            "content-security-policy",
            "default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; \
             img-src 'self' blob: data:; media-src 'self' blob:; font-src 'self'; \
             connect-src 'self'; worker-src 'self'; manifest-src 'self'; base-uri 'none'; \
             form-action 'none'; frame-ancestors 'none'",
        ),
        ("referrer-policy", "no-referrer"),
        ("strict-transport-security", "max-age=31536000"),
        ("x-content-type-options", "nosniff"),
        ("cross-origin-opener-policy", "same-origin"),
        ("cross-origin-embedder-policy", "require-corp"),
        ("cross-origin-resource-policy", "same-origin"),
        (
            "permissions-policy",
            "camera=(self), microphone=(self), geolocation=(), payment=(), usb=()",
        ),
    ];
    let requests = [
        (Method::GET, "/", StatusCode::OK),
        (Method::GET, "/assets/app-Dk3f.js", StatusCode::OK),
        (Method::GET, "/assets/disparu.js", StatusCode::NOT_FOUND),
        (Method::POST, "/", StatusCode::METHOD_NOT_ALLOWED),
        (Method::GET, "/v1/devices", StatusCode::UNAUTHORIZED),
        (Method::GET, "/v1/inconnu", StatusCode::NOT_FOUND),
        (Method::GET, "/v1/login/start", StatusCode::METHOD_NOT_ALLOWED),
    ];
    let server = TestServer::with_site(&SITE);
    for (method, path, status) in requests {
        let request = Request::builder().method(&method).uri(path).body(Body::empty()).unwrap();
        let answer = ask(&server, request).await;
        assert_eq!(answer.status, status, "{method} {path}");
        for (name, value) in expected {
            assert_eq!(answer.header(name), value, "{name}, {method} {path}");
        }
    }
}

/// Sans ce réglage, tous les visiteurs ont l'adresse du proxy : quelques essais
/// ratés bloqueraient tout le monde.
#[tokio::test]
async fn a_forgotten_proxy_setting_is_reported_once() {
    let journal = Journal::start();
    let reported = || journal.text().matches("MESSAGERIE_TRUST_PROXY").count();
    let visit = async |server: &TestServer, forwarded_for: Option<&str>| {
        let mut request = Request::get("/v1/invitations/AAAAAAAAAAAAAAAAAAAAAA");
        if let Some(address) = forwarded_for {
            request = request.header("x-forwarded-for", address);
        }
        let answer = ask(server, request.body(Body::empty()).unwrap()).await;
        assert_eq!(code(&answer.body), "expired");
    };
    visit(&TestServer::behind_a_proxy(), Some("198.51.100.7")).await;
    let server = TestServer::start();
    visit(&server, None).await;
    assert_eq!(reported(), 0, "{}", journal.text());

    visit(&server, Some("198.51.100.7")).await;
    visit(&server, Some("198.51.100.8")).await;
    assert_eq!(reported(), 1, "{}", journal.text());
    for address in ["198.51.100", "203.0.113"] {
        assert!(!journal.text().contains(address), "{address} dans : {}", journal.text());
    }
}

#[tokio::test]
async fn unknown_pages_open_the_app_but_unknown_api_routes_are_404() {
    let server = TestServer::with_site(&SITE);
    for path in ["/", "/index.html", "/ajout/K7Q4", "/v1bis"] {
        let answer = get(&server, path).await;
        assert_eq!(answer.status, StatusCode::OK, "{path}");
        assert_eq!(answer.header("content-type"), "text/html", "{path}");
        assert_eq!(answer.body, PAGE.as_bytes(), "{path}");
    }
    for path in ["/v1", "/v1/", "/v1/inconnu", "/v1/devices/a/b"] {
        let answer = get(&server, path).await;
        assert_eq!(answer.status, StatusCode::NOT_FOUND, "{path}");
        assert_eq!(code(&answer.body), "not_found", "{path}");
    }
}

/// L'app Android et Google lisent ces fichiers : la page du site, à leur place, les tromperait.
#[tokio::test]
async fn files_for_android_are_never_replaced_by_the_page() {
    let server = TestServer::with_site(&SITE);
    for (path, kind, body) in [
        ("/android/messagerie.apk", "application/vnd.android.package-archive", "l'app"),
        ("/windows/Messagerie-installer.exe", "application/octet-stream", "l'installateur"),
        ("/.well-known/assetlinks.json", "application/json", "[]"),
    ] {
        let answer = get(&server, path).await;
        assert_eq!(answer.status, StatusCode::OK, "{path}");
        assert_eq!(answer.header("content-type"), kind, "{path}");
        assert_eq!(answer.header("cache-control"), "no-cache", "{path}");
        assert_eq!(answer.body, body.as_bytes(), "{path}");
    }
    for path in [
        "/android/version.txt",
        "/windows/annonce.txt",
        "/linux/annonce.txt",
        "/.well-known/autre",
        "/android/../../messagerie.db",
    ] {
        let answer = get(&server, path).await;
        assert_eq!(answer.status, StatusCode::NOT_FOUND, "{path}");
        assert_eq!(answer.header("cache-control"), "no-cache", "{path}");
    }
}

#[tokio::test]
async fn files_outside_the_site_are_never_served() {
    let server = TestServer::with_site(&SITE);
    assert!(server.data_dir.path().join("site/../messagerie.db").exists());
    for path in [
        "/../messagerie.db",
        "/%2e%2e/messagerie.db",
        "/..%2fmessagerie.db",
        "/%2e%2e%2fmessagerie.db",
        "/..%5cmessagerie.db",
        "/assets/../../messagerie.db",
        "/assets/%2e%2e/%2e%2e/messagerie.db",
        "/assets/..%2f..%2fmessagerie.db",
        "/%2fetc%2fpasswd",
        "//etc/passwd",
    ] {
        let answer = get(&server, path).await;
        let harmless = answer.status == StatusCode::NOT_FOUND || answer.body == PAGE.as_bytes();
        assert!(harmless, "{path} : {} {:?}", answer.status, String::from_utf8_lossy(&answer.body));
    }
}

/// Le nom d'un fichier de `assets` change avec son contenu. Tout le reste doit
/// être revérifié, sinon une mise à jour n'arriverait jamais.
#[tokio::test]
async fn browsers_only_keep_files_that_never_change() {
    let server = TestServer::with_site(&SITE);
    for (path, expected) in [
        ("/", "no-cache"),
        ("/ajout/K7Q4", "no-cache"),
        ("/favicon.svg", "no-cache"),
        ("/assets/app-Dk3f.js", "public, max-age=31536000, immutable"),
        ("/assets/disparu.js", "no-cache"),
        ("/v1/devices", "no-store"),
        ("/v1/inconnu", "no-store"),
    ] {
        assert_eq!(get(&server, path).await.header("cache-control"), expected, "{path}");
    }
}

#[tokio::test]
async fn compressed_files_go_to_browsers_that_accept_them() {
    let server = TestServer::with_site(&SITE);
    let request = Request::get("/assets/app-Dk3f.js").header(header::ACCEPT_ENCODING, "gzip, br");
    let compressed = ask(&server, request.body(Body::empty()).unwrap()).await;
    assert_eq!(compressed.header("content-encoding"), "br");
    assert_eq!(compressed.header("content-type"), "text/javascript");
    assert_eq!(compressed.header("vary"), "accept-encoding");
    assert_eq!(compressed.body, COMPRESSED.as_bytes());

    let plain = get(&server, "/assets/app-Dk3f.js").await;
    assert_eq!(plain.header("content-encoding"), "");
    assert_eq!(plain.body, SCRIPT.as_bytes());

    let wasm = get(&server, "/assets/core-9aBc.wasm").await;
    assert_eq!(wasm.header("content-type"), "application/wasm");
}

#[test]
fn a_folder_without_the_site_is_refused_at_startup() {
    let data = tempfile::tempdir().unwrap();
    let config = Config {
        data_dir: data.path().to_owned(),
        listen: "127.0.0.1:0".parse().unwrap(),
        web_dir: Some(data.path().join("oubli")),
        proxy: Proxy::None,
        account_bytes: 0,
        reserve_bytes: 0,
        relay: None,
        site: None,
    };
    let error =
        app(&config, Arc::new(SystemClock), Arc::new(Https::default())).err().unwrap().to_string();
    assert!(error.contains("oubli") && error.contains("MESSAGERIE_WEB_DIR"), "{error}");
}
