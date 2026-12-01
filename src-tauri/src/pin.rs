use serde::Serialize;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PinMetadata {
    pub id: u64,
    pub title: String,
    pub width: u32,
    pub height: u32,
}

pub struct PinItem {
    pub meta: PinMetadata,
    pub png_bytes: Vec<u8>,
}

pub struct PinState {
    items: Mutex<HashMap<u64, PinItem>>,
    next_id: AtomicU64,
}

impl Default for PinState {
    fn default() -> Self {
        Self {
            items: Mutex::new(HashMap::new()),
            next_id: AtomicU64::new(1),
        }
    }
}

impl PinState {
    pub fn insert(&self, title: String, width: u32, height: u32, png_bytes: Vec<u8>) -> PinMetadata {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let meta = PinMetadata {
            id,
            title,
            width,
            height,
        };
        self.items
            .lock()
            .expect("pin items lock poisoned")
            .insert(id, PinItem { meta: meta.clone(), png_bytes });
        meta
    }

    pub fn get_meta(&self, id: u64) -> Option<PinMetadata> {
        self.items
            .lock()
            .expect("pin items lock poisoned")
            .get(&id)
            .map(|item| item.meta.clone())
    }

    pub fn get_png(&self, id: u64) -> Option<Vec<u8>> {
        self.items
            .lock()
            .expect("pin items lock poisoned")
            .get(&id)
            .map(|item| item.png_bytes.clone())
    }

    pub fn remove(&self, id: u64) {
        self.items
            .lock()
            .expect("pin items lock poisoned")
            .remove(&id);
    }
}
