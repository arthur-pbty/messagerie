//! Demandes au serveur avec `fetch`, dans une page ou dans un Worker.

use async_trait::async_trait;
use js_sys::{Function, Promise, Uint8Array};
use messagerie_core::{Method, NetworkError, Request, Response, Transport};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    AbortSignal, Headers, RequestCache, RequestCredentials, RequestInit, RequestRedirect,
};

/// Quand abandonner une demande.
pub enum Fetch {
    Until(AbortSignal),
    /// À demander avant chacune.
    Limited(Limit),
}

impl Fetch {
    fn signal(&self) -> Result<AbortSignal, JsValue> {
        match self {
            Self::Until(signal) => Ok(signal.clone()),
            Self::Limited(limit) => limit.call0(&JsValue::UNDEFINED)?.dyn_into(),
        }
    }
}

#[async_trait(?Send)]
impl Transport for Fetch {
    async fn send(&self, request: Request) -> Result<Response, NetworkError> {
        let sent = async { send(&request, &self.signal()?).await };
        sent.await.map_err(|_| NetworkError)
    }
}

async fn send(request: &Request, signal: &AbortSignal) -> Result<Response, JsValue> {
    let headers = Headers::new()?;
    let kind = if request.binary { "application/octet-stream" } else { "application/json" };
    headers.set("content-type", kind)?;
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
    #[wasm_bindgen(extends = Function, typescript_type = "() => AbortSignal")]
    pub type Limit;

    fn fetch(path: &str, options: &RequestInit) -> Promise;
}
