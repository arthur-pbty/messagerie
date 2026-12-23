//! Enregistre sur l'appareil, avec `web/src/core/storage.ts`.

use async_trait::async_trait;
use js_sys::{Map, Uint8Array};
use messagerie_core::{Record, Storage, StorageError};
use wasm_bindgen::prelude::*;
use zeroize::Zeroizing;

#[wasm_bindgen(typescript_custom_section)]
const IMPORT: &str = "import type { DeviceStorage } from '../storage.ts';";

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(typescript_type = "DeviceStorage")]
    pub type Disk;

    #[wasm_bindgen(method, catch)]
    async fn read(this: &Disk, name: &str) -> Result<JsValue, JsValue>;

    #[wasm_bindgen(method, catch)]
    async fn write(this: &Disk, records: &Map) -> Result<(), JsValue>;

    #[wasm_bindgen(method, catch)]
    async fn replace(this: &Disk, records: &Map) -> Result<(), JsValue>;
}

#[async_trait(?Send)]
impl Storage for Disk {
    async fn read(&self, key: &str) -> Result<Option<Zeroizing<Vec<u8>>>, StorageError> {
        let Ok(value) = self.read(key).await.map_err(report)?.dyn_into::<Uint8Array>() else {
            return Ok(None);
        };
        let bytes = Zeroizing::new(value.to_vec());
        erase(&value);
        Ok(Some(bytes))
    }

    async fn write(&self, records: Vec<Record>) -> Result<(), StorageError> {
        let (map, copies) = to_js(records);
        let written = self.write(&map).await;
        copies.iter().for_each(erase);
        written.map_err(report)
    }

    async fn replace(&self, records: Vec<Record>) -> Result<(), StorageError> {
        let (map, copies) = to_js(records);
        let written = self.replace(&map).await;
        copies.iter().for_each(erase);
        written.map_err(report)
    }
}

/// Rend aussi les copies, à effacer une fois chiffrées.
fn to_js(records: Vec<Record>) -> (Map, Vec<Uint8Array>) {
    let (map, mut copies) = (Map::new(), Vec::new());
    for Record { key, value } in records {
        let copy = value.map(|value| Uint8Array::from(value.as_slice()));
        map.set(&key.into(), &copy.clone().into());
        copies.extend(copy);
    }
    (map, copies)
}

fn erase(copy: &Uint8Array) {
    copy.fill(0, 0, copy.length());
}

fn report(error: JsValue) -> StorageError {
    web_sys::console::error_1(&error);
    StorageError
}
