//! Source-path-scoped literal LaTeX completion index. Unopened sources are
//! sampled only at index refresh; open buffers replace their own entries.
use crate::{Document, Session, preflight, search};
use pho_typeset_project::{FileKind, MAX_FILE_BYTES};
use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};

#[derive(Default)]
pub(crate) struct Index {
    disk: BTreeMap<PathBuf, Vec<String>>,
    explicit_open: BTreeSet<PathBuf>,
    live: RefCell<BTreeMap<PathBuf, Live>>,
}

struct Live {
    text: String,
    labels: Vec<String>,
}

fn labels(text: &str) -> Vec<String> {
    let mut labels: Vec<_> = preflight::latex_label_locations(text).into_iter().map(|location| location.key).collect();
    labels.sort_unstable();
    labels.dedup();
    labels
}

impl Index {
    pub(crate) fn forget_open(&mut self, path: &Path) {
        self.explicit_open.remove(path);
        self.live.get_mut().remove(path);
    }

    pub(crate) fn choices(&self, active: &Path, documents: &[Document]) -> Vec<String> {
        let authorized = |path: &Path| self.disk.contains_key(path) || self.explicit_open.contains(path);
        if !authorized(active) {
            return Vec::new();
        }
        let mut open = BTreeSet::new();
        let mut remaining = search::MAX_BYTES;
        for doc in documents.iter().filter(|doc| authorized(&doc.path)) {
            if !open.insert(doc.path.clone()) || doc.text.len() as u64 > MAX_FILE_BYTES {
                return Vec::new();
            }
            let Some(next) = remaining.checked_sub(doc.text.len()) else { return Vec::new() };
            remaining = next;
        }
        let mut live = self.live.borrow_mut();
        live.retain(|path, _| open.contains(path));
        let mut result = BTreeSet::new();
        for (path, indexed) in &self.disk {
            if !open.contains(path) {
                result.extend(indexed.iter().cloned());
            }
        }
        for path in &open {
            let Some(doc) = documents.iter().find(|doc| doc.path == *path) else { return Vec::new() };
            let entry = live.entry(path.clone()).or_insert_with(|| Live { text: doc.text.clone(), labels: labels(&doc.text) });
            // Exact text comparison also covers direct mutable buffer callers
            // before revision/dirty notification. Unchanged frames never lex.
            if entry.text != doc.text {
                entry.labels = labels(&doc.text);
                entry.text.clone_from(&doc.text);
            }
            result.extend(entry.labels.iter().cloned());
        }
        result.into_iter().collect()
    }
}

impl Session {
    pub(crate) fn refresh_latex_label_completion(&mut self) {
        let Some(index) = self.sample_latex_label_completion() else {
            self.latex_label_completion = Index::default();
            return;
        };
        self.latex_label_completion = index;
        let mut remaining = search::MAX_BYTES;
        for index in 0..self.documents.len() {
            let document = &self.documents[index];
            if self.latex_label_completion.disk.contains_key(&document.path) || FileKind::from_path(&document.path) != FileKind::Tex {
                continue;
            }
            let Some(next) = remaining.checked_sub(document.original.len()) else { break };
            remaining = next;
            self.authorize_open_latex_completion(index);
        }
    }

    /// A file explicitly opened in the project can be newer than its
    /// inventory. Admit only that checked original, only while the tab is
    /// open. Reopening rechecks it; no unopened index entry is synthesized.
    pub(crate) fn authorize_open_latex_completion(&mut self, index: usize) {
        let cache = &mut self.latex_label_completion;
        cache.explicit_open.retain(|path| self.documents.iter().any(|doc| doc.path == *path));
        let Some(doc) = self.documents.get(index) else { return };
        if cache.disk.contains_key(&doc.path) || FileKind::from_path(&doc.path) != FileKind::Tex {
            return;
        }
        cache.explicit_open.remove(&doc.path);
        if cache.explicit_open.len() >= 512 {
            return;
        }
        let Some(project) = self.project.as_ref() else { return };
        let Some(pin) = self.review_root_pin.as_ref() else { return };
        let Ok(root) = search::pinned_root(project, pin) else { return };
        let Ok(relative) = doc.path.strip_prefix(project.root()) else { return };
        if !relative.components().all(|part| matches!(part, std::path::Component::Normal(_))) {
            return;
        }
        let Ok(Some(disk)) = search::read_source(&root, relative, &mut (MAX_FILE_BYTES as usize)) else { return };
        if disk == doc.original && root.verify_file_identity(pin).is_ok() {
            cache.explicit_open.insert(doc.path.clone());
        }
    }

    fn sample_latex_label_completion(&self) -> Option<Index> {
        let project = self.project.as_ref()?;
        let pin = self.review_root_pin.as_ref()?;
        let root = search::pinned_root(project, pin).ok()?;
        let mut disk = BTreeMap::new();
        let mut remaining = search::MAX_BYTES;
        for file in project.files().iter().filter(|file| file.kind == FileKind::Tex) {
            if disk.len() >= 512 || project.root().join(&file.relative) != file.path || disk.contains_key(&file.path) {
                return None;
            }
            let relative = file.path.strip_prefix(project.root()).ok()?;
            let text = search::read_source(&root, relative, &mut remaining).ok()??;
            disk.insert(file.path.clone(), labels(&text));
        }
        root.verify_file_identity(pin).ok()?;
        Some(Index { disk, explicit_open: BTreeSet::new(), live: RefCell::default() })
    }
}
