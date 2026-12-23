//! Demandes au serveur avec `fetch`, dans une page ou dans un Worker.

use async_trait::async_trait;
use js_sys::{Promise, Uint8Array};
use messagerie_core::{Method, NetworkError, Request, Response, Transport};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    AbortSignal, Headers, RequestCache, RequestCredentials, RequestInit, RequestRedirect,
};

const TIMEOUT_MILLISECONDS: u32 = 30_000;

pub struct Fetch {
    /// Qui décide d'abandonner, à la place de `TIMEOUT_MILLISECONDS`.
    until: Option<AbortSignal>,
}

impl Fetch {
    pub fn new() -> Self {
        Self { until: None }
    }

    pub fn until(signal: AbortSignal) -> Self {
        Self { until: Some(signal) }
    }
}

#[async_trait(?Send)]
impl Transport for Fetch {
    async fn send(&self, request: Request) -> Result<Response, NetworkError> {
        let timeout = || AbortSignal::timeout_with_u32(TIMEOUT_MILLISECONDS);
        let signal = self.until.clone().unwrap_or_else(timeout);
        send(&request, &signal).await.map_err(|_| NetworkError)
    }
}

async fn send(request: &Request, signal: &AbortSignal) -> Result<Response, JsValue> {
    let headers = Headers::new()?;
    headers.set("content-type", "application/json")?;
    if let Some(token) = &request.token {
        headers.set("authorization", &format!("Bearer {token}"))?;
    }
    let options = RequestInit::new();
    options.set_method(match request.method {
        Method::Get => "GET",
        Method::Post => "POST",
        Method::Delete => "DELETE",
    });
    options.set_headers(&headers);
    options.set_credentials(RequestCredentials::Omit);
    options.set_cache(RequestCache::NoStore);
    options.set_redirect(RequestRedirect::Error);
    options.set_signal(Some(signal));
    if request.method == Method::Post {
        options.set_body(&Uint8Array::from(request.body.as_slice()));
    }

    let response = JsFuture::from(fetch(&request.path, &options)).await?;
    let response: web_sys::Response = response.dyn_into()?;
    let body = JsFuture::from(response.array_buffer()?).await?;
    Ok(Response { status: response.status(), body: Uint8Array::new(&body).to_vec() })
}

#[wasm_bindgen]
extern "C" {
    fn fetch(path: &str, options: &RequestInit) -> Promise;
}
