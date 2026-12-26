//! FAC1b1: one-use notification of a completed positive checked Save.
//! This is event identity, not an immutable source snapshot or a fingerprint.
//! Only the in-process GUI uses it; no externally routable command mints one.

use std::{path::PathBuf, sync::Arc};

use crate::{EngineError, Result, Session};

/// The existing Save route that actually completed the checked write.
#[doc(hidden)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VerifiedSaveOrigin {
    Autosave,
    Explicit,
}

pub(super) struct Identity {
    origin: VerifiedSaveOrigin,
    activation: Arc<()>,
    saved_source_epoch: Arc<()>,
    root: PathBuf,
    main: PathBuf,
    revision: u64,
}

/// Opaque in-process notification. Cloning does not grant another use.
#[doc(hidden)]
#[derive(Clone)]
pub struct VerifiedSaveEvent(Arc<Identity>);

/// The actual successful write count and optional one-use notification.
/// Reference saves retain their distinct manual-only behavior.
#[doc(hidden)]
pub struct VerifiedSaveOutcome {
    written: usize,
    event: Option<VerifiedSaveEvent>,
}

impl VerifiedSaveOutcome {
    pub fn written(&self) -> usize {
        self.written
    }

    pub fn into_event(self) -> Option<VerifiedSaveEvent> {
        self.event
    }
}

impl Session {
    /// Run the existing checked explicit Save/Save All once, preserving its
    /// exact positive result after recovery completion. No new write path.
    #[doc(hidden)]
    pub fn save_with_event(&mut self, all: bool) -> Result<VerifiedSaveOutcome> {
        self.verified_save_event = None;
        let reference = self.local_reference_pending_path().is_some_and(|path| all || self.active_document().is_some_and(|doc| doc.path == path));
        let written = if all {
            self.save_all()?
        } else {
            let index = self.active.ok_or(EngineError::NoProject)?;
            usize::from(self.save_document_written(index)?)
        };
        Ok(self.finish_save_event(written, VerifiedSaveOrigin::Explicit, !reference))
    }

    /// Run the existing checked native-path autosave once. A no-op or error,
    /// including a partially saved prefix, cannot mint an event.
    #[doc(hidden)]
    pub fn autosave_except_with_event(&mut self, excluded: &[PathBuf]) -> Result<VerifiedSaveOutcome> {
        let written = self.autosave_except(excluded)?;
        Ok(self.finish_save_event(written, VerifiedSaveOrigin::Autosave, true))
    }

    fn finish_save_event(&mut self, written: usize, origin: VerifiedSaveOrigin, eligible: bool) -> VerifiedSaveOutcome {
        let event = if written > 0
            && eligible
            && let Some(project) = &self.project
        {
            let identity = Arc::new(Identity {
                origin,
                activation: self.build_activation.clone(),
                saved_source_epoch: self.saved_source_epoch.clone(),
                root: project.root().to_owned(),
                main: project.main().to_owned(),
                revision: self.revision,
            });
            self.verified_save_event = Some(identity.clone());
            Some(VerifiedSaveEvent(identity))
        } else {
            None
        };
        VerifiedSaveOutcome { written, event }
    }

    /// Consume only this exact current notification, before any build side
    /// effects. A mismatched old token cannot retire a newer live receipt.
    /// A matching but stale notification is retired, never deferred/retried.
    #[doc(hidden)]
    pub fn consume_verified_save_event(&mut self, event: &VerifiedSaveEvent) -> Option<VerifiedSaveOrigin> {
        if !self.verified_save_event.as_ref().is_some_and(|current| Arc::ptr_eq(current, &event.0)) {
            return None;
        }
        let identity = self.verified_save_event.take()?;
        (Arc::ptr_eq(&identity.activation, &self.build_activation)
            && Arc::ptr_eq(&identity.saved_source_epoch, &self.saved_source_epoch)
            && identity.revision == self.revision
            && self.project.as_ref().is_some_and(|project| project.root() == identity.root && project.main() == identity.main))
        .then_some(identity.origin)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::BufferEdit;

    fn fixture() -> (tempfile::TempDir, tempfile::TempDir, Session) {
        let root = tempfile::tempdir().unwrap_or_else(|error| panic!("synthetic root: {error}"));
        let state = tempfile::tempdir().unwrap_or_else(|error| panic!("synthetic state: {error}"));
        std::fs::write(root.path().join("main.tex"), "Main").unwrap_or_else(|error| panic!("synthetic main: {error}"));
        std::fs::write(root.path().join("other.tex"), "Other").unwrap_or_else(|error| panic!("synthetic other: {error}"));
        let mut session = Session::with_recovery(state.path().join("recovery"));
        session.open_project(root.path()).unwrap_or_else(|error| panic!("synthetic open: {error}"));
        (root, state, session)
    }

    fn edit(session: &mut Session, after: &str) {
        let doc = session.active_document().unwrap_or_else(|| panic!("active synthetic document"));
        let path = doc.path.clone();
        let before = doc.text.clone();
        assert_ne!(before, after);
        assert_eq!(
            session
                .apply_transaction(vec![BufferEdit { path, before, after: after.into() }])
                .unwrap_or_else(|error| panic!("synthetic edit: {error}")),
            1,
        );
    }

    #[test]
    fn fac1b1_event_origin_and_exact_positive_count_are_single_use() {
        let (root, _state, mut session) = fixture();
        edit(&mut session, "Explicit");
        let outcome = session.save_with_event(false).unwrap();
        assert_eq!(outcome.written(), 1);
        let explicit = outcome.into_event().expect("actual positive explicit Save");
        let duplicate = explicit.clone();
        assert_eq!(std::fs::read_to_string(root.path().join("main.tex")).unwrap(), "Explicit");
        assert_eq!(session.consume_verified_save_event(&explicit), Some(VerifiedSaveOrigin::Explicit));
        assert_eq!(session.consume_verified_save_event(&duplicate), None);

        edit(&mut session, "Automatic");
        let outcome = session.autosave_except_with_event(&[]).unwrap();
        assert_eq!(outcome.written(), 1);
        let automatic = outcome.into_event().expect("actual positive autosave");
        assert_eq!(std::fs::read_to_string(root.path().join("main.tex")).unwrap(), "Automatic");
        assert_eq!(session.consume_verified_save_event(&explicit), None);
        assert_eq!(session.consume_verified_save_event(&automatic), Some(VerifiedSaveOrigin::Autosave));
        assert_eq!(session.consume_verified_save_event(&automatic), None);
    }

    #[test]
    fn fac1b1_distinct_same_byte_positive_writes_do_not_share_event_identity() {
        let (root, _state, mut session) = fixture();
        edit(&mut session, "First intermediate");
        edit(&mut session, "Main");
        let first = session.autosave_except_with_event(&[]).unwrap();
        assert_eq!(first.written(), 1);
        let first = first.into_event().expect("first same-byte write");
        assert_eq!(std::fs::read_to_string(root.path().join("main.tex")).unwrap(), "Main");

        edit(&mut session, "Second intermediate");
        edit(&mut session, "Main");
        let second = session.save_with_event(true).unwrap();
        assert_eq!(second.written(), 1);
        let second = second.into_event().expect("second same-byte write");
        assert_eq!(std::fs::read_to_string(root.path().join("main.tex")).unwrap(), "Main");
        assert_eq!(session.consume_verified_save_event(&first), None, "an old event must not retire the newer one");
        assert_eq!(session.consume_verified_save_event(&second), Some(VerifiedSaveOrigin::Explicit));
        assert_eq!(session.consume_verified_save_event(&second), None);
    }

    #[test]
    fn fac1b1_noop_partial_and_legacy_saves_cannot_mint_a_receipt() {
        let (root, _state, mut session) = fixture();
        edit(&mut session, "Positive prior");
        let prior = session.save_with_event(false).unwrap().into_event().unwrap();
        let noop = session.autosave_except_with_event(&[]).unwrap();
        assert_eq!(noop.written(), 0);
        assert!(noop.into_event().is_none());
        assert_eq!(session.consume_verified_save_event(&prior), None);

        edit(&mut session, "Saved prefix");
        let other = root.path().join("other.tex");
        session.open_file(&other).unwrap();
        edit(&mut session, "Unsaved other");
        std::fs::write(&other, "External other").unwrap();
        assert!(session.save_with_event(true).is_err());
        assert!(session.verified_save_event.is_none());
        assert_eq!(std::fs::read_to_string(root.path().join("main.tex")).unwrap(), "Saved prefix");
        assert_eq!(std::fs::read_to_string(&other).unwrap(), "External other");
        assert!(session.active_document().unwrap().dirty);

        // Keep the legacy transport and ordinary Rust return types unchanged.
        session.take_disk(session.active_index().unwrap(), "External other").unwrap();
        edit(&mut session, "Legacy active");
        assert_eq!(session.execute("file.save", &serde_json::json!({})).unwrap(), serde_json::json!({"ok":true}));
        assert!(session.verified_save_event.is_none());
        edit(&mut session, "Legacy all");
        assert_eq!(session.execute("file.save_all", &serde_json::json!({})).unwrap(), serde_json::json!({"saved":1}));
        assert!(session.verified_save_event.is_none());
        edit(&mut session, "Legacy auto");
        assert_eq!(session.autosave_except(&[]).unwrap(), 1);
        assert!(session.verified_save_event.is_none());
    }

    #[test]
    fn fac1b1_mutation_and_project_reopen_retire_event_even_if_numeric_revision_matches() {
        let (root, _state, mut session) = fixture();
        edit(&mut session, "First saved");
        let old = session.save_with_event(false).unwrap().into_event().unwrap();
        let previous = session.revision();
        edit(&mut session, "Unsaved next");
        // Model numeric recurrence without billions of edits. The real
        // mutation above already revoked the exact live object.
        session.revision = previous;
        assert_eq!(session.consume_verified_save_event(&old), None);
        let saved = session.save_with_event(false).unwrap().into_event().unwrap();

        let other_root = tempfile::tempdir().unwrap();
        std::fs::write(other_root.path().join("main.tex"), "Other project").unwrap();
        session.open_project(other_root.path()).unwrap();
        session.open_project(root.path()).unwrap();
        assert_eq!(session.consume_verified_save_event(&saved), None);
        edit(&mut session, "Reopened saved");
        let fresh = session.save_with_event(false).unwrap().into_event().unwrap();
        assert_eq!(session.consume_verified_save_event(&saved), None);
        assert_eq!(session.consume_verified_save_event(&fresh), Some(VerifiedSaveOrigin::Explicit));
    }
}
