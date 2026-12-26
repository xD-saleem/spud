use super::{COPY_LIMIT, JsonViewerEngine};
use crate::json_viewer_engine::{
    storage::bytes::ByteSource,
    syntax::{strings::decode_string, value_window::N_MAX},
};

impl JsonViewerEngine {
    pub fn json_path(&self, path: &[u64]) -> String {
        self.nav()
            .resolve(path)
            .map_or_else(|| "$".into(), |infos| self.nav().json_path(&infos))
    }

    /// Reveal only the ancestors of a search hit.
    pub fn reveal_offset(&mut self, offset: u64) -> Option<(u64, Vec<u64>)> {
        if offset >= self.skeleton.indexed_until && !self.skeleton.complete {
            return None;
        }
        let infos = self.nav().locate(offset);
        if infos.is_empty() {
            return None;
        }
        let path: Vec<_> = infos.iter().map(|i| i.ordinal).collect();
        for (i, info) in infos.iter().enumerate().take(infos.len().saturating_sub(1)) {
            if let Some(reference) = info.node_ref() {
                self.expand_ref(&path[..=i], reference);
            }
        }
        Some((self.row_of(&path)?, path))
    }

    pub fn copy_key(&self, path: &[u64]) -> Option<String> {
        let infos = self.nav().resolve(path)?;
        let key = infos.last()?.key?;
        let window = self.source.window(key, COPY_LIMIT as usize + 2);
        let (text, truncated) = decode_string(window.bytes(), key, COPY_LIMIT as usize);
        (!truncated).then_some(text)
    }

    pub fn copy_value(&self, path: &[u64]) -> Option<String> {
        let nav = self.nav();
        let infos = nav.resolve(path)?;
        let info = infos.last()?;
        // A partial scalar or growing container may not have an exact end yet.
        if info.partial
            || info
                .big
                .and_then(|i| self.skeleton.container(i))
                .is_some_and(|c| c.is_open())
        {
            return None;
        }
        if !info.kind.is_container() && info.n >= u64::from(N_MAX) {
            return None;
        }
        let end = nav.value_end(info);
        if end < info.value || end - info.value > COPY_LIMIT || end > self.size() {
            return None;
        }
        Some(String::from_utf8_lossy(&self.source.read_range(info.value, end)).into_owned())
    }
}
