//! Le site, et ce que les navigateurs ont le droit d'en faire.

use std::path::Path;

use axum::{
    Router,
    http::{HeaderName, HeaderValue, header},
    middleware::map_response,
    response::Response,
};
use tower_http::services::{ServeDir, ServeFile};

/// Même si quelqu'un réussissait à glisser du code dans une page, le navigateur
/// refuserait de l'exécuter, ou d'envoyer quoi que ce soit ailleurs qu'ici.
const SECURITY: [(HeaderName, HeaderValue); 8] = [
    (
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(
            "default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; \
             img-src 'self' blob: data:; media-src 'self' blob:; font-src 'self'; \
             connect-src 'self'; worker-src 'self'; manifest-src 'self'; base-uri 'none'; \
             form-action 'none'; frame-ancestors 'none'",
        ),
    ),
    // Une fois venu, le navigateur ne repasse plus jamais par une adresse sans HTTPS.
    (header::STRICT_TRANSPORT_SECURITY, HeaderValue::from_static("max-age=31536000")),
    (header::REFERRER_POLICY, HeaderValue::from_static("no-referrer")),
    (header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff")),
    (
        HeaderName::from_static("cross-origin-opener-policy"),
        HeaderValue::from_static("same-origin"),
    ),
    (
        HeaderName::from_static("cross-origin-embedder-policy"),
        HeaderValue::from_static("require-corp"),
    ),
    (
        HeaderName::from_static("cross-origin-resource-policy"),
        HeaderValue::from_static("same-origin"),
    ),
    (
        HeaderName::from_static("permissions-policy"),
        HeaderValue::from_static(
            "camera=(self), microphone=(self), geolocation=(), payment=(), usb=()",
        ),
    ),
];

pub async fn secured(mut response: Response) -> Response {
    response.headers_mut().extend(SECURITY);
    response
}

/// Une adresse inconnue ouvre l'app, qui sait quoi en faire. Sauf là où Android, Google et
/// les apps des ordinateurs cherchent un fichier : s'il manque, ils doivent le savoir.
pub fn site(dir: &Path) -> Router {
    let page = ServeFile::new(dir.join("index.html")).precompressed_br();
    let files = ServeDir::new(dir).precompressed_br().fallback(page);
    let assets = ServeDir::new(dir.join("assets")).precompressed_br();
    let android = ServeDir::new(dir.join("android"));
    let windows = ServeDir::new(dir.join("windows"));
    let linux = ServeDir::new(dir.join("linux"));
    let well_known = ServeDir::new(dir.join(".well-known"));
    Router::new()
        .fallback_service(files)
        .nest_service("/android", android)
        .nest_service("/windows", windows)
        .nest_service("/linux", linux)
        .nest_service("/.well-known", well_known)
        .layer(map_response(checked_every_time))
        .nest_service("/assets", Router::new().fallback_service(assets).layer(map_response(kept)))
}

async fn checked_every_time(response: Response) -> Response {
    cached(response, "no-cache")
}

/// Le nom de ces fichiers change avec leur contenu.
async fn kept(response: Response) -> Response {
    if response.status().is_client_error() {
        return checked_every_time(response).await;
    }
    cached(response, "public, max-age=31536000, immutable")
}

/// Les réponses de l'API ne doivent rester sur aucun disque.
pub async fn never_stored(response: Response) -> Response {
    cached(response, "no-store")
}

fn cached(mut response: Response, policy: &'static str) -> Response {
    response.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static(policy));
    response
}
