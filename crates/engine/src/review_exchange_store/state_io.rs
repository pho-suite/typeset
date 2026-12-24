//! Checked private metadata storage. No path from a packet is used for I/O. All
//! publication requires the live project's cooperating recovery lock and checked
//! root, exact prior bytes/file identity, and one validated staged replacement.

use std::{ffi::OsStr, io::Write as _};

use crate::{
    ReviewProjectGuard, Session,
    history_io::{CheckedFile, Directory, RootIdentity},
};

use super::*;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StoreContents {
    Missing,
    Legacy(Vec<LegacyLocalRecord>),
    Versioned(Box<LocalState>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Publication {
    Unchanged,
    Published { backup: Option<PathBuf> },
}

/// A migration plan assigns identities once and retains the exact original bytes.
/// It has no authority to publish until explicit confirmation of the checked snapshot.
pub struct UpgradePlan {
    before: Option<Vec<u8>>,
    after: LocalState,
    backup_id: Option<String>,
}
impl UpgradePlan {
    pub fn after(&self) -> &LocalState {
        &self.after
    }
}

/// A checked snapshot pins the actual project, private state directory and existing
/// regular file, not path names. Keep the file handle live to prevent Unix inode
/// reuse across an unlink. Long-lived identity pins share deletion on Windows;
/// checked ancestor handles are obtained again during each read/publish operation.
pub struct StoreSnapshot {
    root: PathBuf,
    state_dir: PathBuf,
    root_pin: RootIdentity,
    state_pin: RootIdentity,
    file_pin: Option<RootIdentity>,
    file: Option<CheckedFile>,
    contents: StoreContents,
    #[cfg(test)]
    pub(super) fail_backup_readback: bool,
    #[cfg(test)]
    pub(super) fail_after_publish: bool,
}

/// Pinned location, independent of the file identity intentionally replaced by
/// an issued-receipt transaction. A fresh reload must use these same directories.
pub(super) struct StoreLocation {
    pub(super) root: PathBuf,
    pub(super) state_dir: PathBuf,
    root_pin: RootIdentity,
    state_pin: RootIdentity,
}
impl StoreLocation {
    pub(super) fn verify(&self, snapshot: &StoreSnapshot) -> StoreResult<()> {
        conflict_unless(
            self.root == snapshot.root
                && self.state_dir == snapshot.state_dir
                && self.root_pin.same(&snapshot.root_pin)?
                && self.state_pin.same(&snapshot.state_pin)?,
            "checked project/private review location changed; reopen the store",
        )
    }
}

struct Context {
    _project_guard: ReviewProjectGuard,
    root: PathBuf,
    state_dir: PathBuf,
    project_directory: Directory,
    directory: Directory,
}

/// Exactly the existing legacy comments_store filename convention. The FNV name is
/// only a local path key (not identity or a source fingerprint); the v2 private
/// envelope must also contain the exact opened canonical project root.
fn comments_name(root: &Path) -> String {
    let hash =
        root.as_os_str().as_encoded_bytes().iter().fold(0xcbf29ce484222325_u64, |hash, byte| (hash ^ u64::from(*byte)).wrapping_mul(0x100000001b3));
    format!("comments-{hash:016x}.json")
}

fn session_guard(session: &Session) -> StoreResult<ReviewProjectGuard> {
    session.review_project_guard().map_err(|error| StoreError::Io(io::Error::other(error.to_string())))
}

fn root_and_state(session: &Session) -> StoreResult<(PathBuf, PathBuf)> {
    let root = session.project().ok_or(StoreError::Conflict("open a project before using the review store"))?.root().to_path_buf();
    let recovery = session.recovery.as_ref().ok_or(StoreError::Conflict("review store requires a live recovery lock"))?;
    conflict_unless(recovery.root.as_os_str() == root.as_os_str(), "recovery lock belongs to another project")?;
    // The directory is the host's existing private state location, not a review
    // path supplied in a packet. Resolve the authorized spelling once (e.g. /var
    // on macOS), then check every canonical ancestor and retain its identity.
    let supplied = session.recovery_dir.as_ref().ok_or(StoreError::Conflict("private recovery directory is unavailable"))?;
    let state_dir = supplied.canonicalize()?;
    Ok((root, state_dir))
}

impl Context {
    fn open(session: &Session) -> StoreResult<Self> {
        let guard = session_guard(session)?;
        let (root, state_dir) = root_and_state(session)?;
        let project_directory = Directory::open(&root)?;
        let directory = Directory::open(&state_dir)?;
        session.recovery.as_ref().ok_or(StoreError::Conflict("recovery lock is unavailable"))?.verify_review_lock(&state_dir)?;
        Ok(Self { _project_guard: guard, root, state_dir, project_directory, directory })
    }

    fn verify(&self, session: &Session, root_pin: &RootIdentity, state_pin: &RootIdentity) -> StoreResult<()> {
        let _guard = session_guard(session)?;
        let (root, state) = root_and_state(session)?;
        conflict_unless(
            root.as_os_str() == self.root.as_os_str() && state.as_os_str() == self.state_dir.as_os_str(),
            "project or private state location changed",
        )?;
        self.project_directory.verify_identity(root_pin)?;
        self.directory.verify_identity(state_pin)?;
        session.recovery.as_ref().ok_or(StoreError::Conflict("recovery lock is unavailable"))?.verify_review_lock(&self.state_dir)?;
        Ok(())
    }

    fn name(&self) -> String {
        comments_name(&self.root)
    }

    fn pin_existing(&self) -> StoreResult<Option<RootIdentity>> {
        match self.directory.pin_regular(OsStr::new(&self.name())) {
            Ok(pin) => Ok(Some(pin)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error.into()),
        }
    }

    fn read_pinned(&self, pin: &RootIdentity) -> StoreResult<CheckedFile> {
        Ok(self.directory.read_pinned(OsStr::new(&self.name()), wire::MAX_PACKET_BYTES as u64, Some(pin))?)
    }

    // Observation only, for post-publication checked reload/readback. This is not
    // used to authorize a snapshot or replacement.
    fn read(&self) -> StoreResult<Option<CheckedFile>> {
        match self.directory.read(OsStr::new(&self.name()), wire::MAX_PACKET_BYTES as u64) {
            Ok(file) => Ok(Some(file)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error.into()),
        }
    }
}

impl StoreSnapshot {
    /// Load only checked bytes. Missing, raw v1 and v2 are distinct; malformed or
    /// unsupported existing files fail closed. Opening never upgrades or creates.
    pub fn load(session: &Session) -> StoreResult<Self> {
        let context = Context::open(session)?;
        let root_pin = context.project_directory.pin_identity()?;
        let state_pin = context.directory.pin_identity()?;
        let file_pin = context.pin_existing()?;
        // Establish the live regular-file identity BEFORE reading any snapshot bytes.
        // If a name was absent, do not read a newly appeared unpinned replacement.
        let file = file_pin.as_ref().map(|pin| context.read_pinned(pin)).transpose()?;
        let contents = match file.as_ref() {
            Some(file) => decode_local(&file.bytes, &context.root)?,
            None => StoreContents::Missing,
        };
        context.verify(session, &root_pin, &state_pin)?;
        Ok(Self {
            root: context.root,
            state_dir: context.state_dir,
            root_pin,
            state_pin,
            file_pin,
            file,
            contents,
            #[cfg(test)]
            fail_backup_readback: false,
            #[cfg(test)]
            fail_after_publish: false,
        })
    }

    pub(super) fn pin_location(&self) -> StoreResult<StoreLocation> {
        Ok(StoreLocation {
            root: self.root.clone(),
            state_dir: self.state_dir.clone(),
            root_pin: self.root_pin.try_clone()?,
            state_pin: self.state_pin.try_clone()?,
        })
    }

    pub fn contents(&self) -> &StoreContents {
        &self.contents
    }

    pub(super) fn store_path(&self) -> PathBuf {
        self.state_dir.join(comments_name(&self.root))
    }

    #[cfg(all(test, unix))]
    pub(super) fn test_pinned_file_metadata(&self) -> io::Result<std::fs::Metadata> {
        self.file_pin.as_ref().ok_or_else(|| io::Error::other("missing test file pin"))?.test_metadata()
    }

    /// Plan an opt-in local upgrade without writing anything. The last proposed ID,
    /// when a legacy file exists, names its unique no-clobber byte-exact backup.
    pub fn plan_upgrade(&self, ids: IdPool) -> StoreResult<UpgradePlan> {
        let records = match &self.contents {
            StoreContents::Missing => &[][..],
            StoreContents::Legacy(records) => records.as_slice(),
            StoreContents::Versioned(_) => return Err(StoreError::Conflict("review store has already been upgraded")),
        };
        let (after, mut allocator) = migrate(self.root.clone(), records, ids)?;
        let before = self.file.as_ref().map(|file| file.bytes.clone());
        let backup_id = if before.is_some() { Some(allocator.take()?) } else { None };
        Ok(UpgradePlan { before, after, backup_id })
    }

    fn revalidate(&self, session: &Session) -> StoreResult<(Context, Option<CheckedFile>)> {
        let context = Context::open(session)?;
        conflict_unless(
            context.root.as_os_str() == self.root.as_os_str() && context.state_dir.as_os_str() == self.state_dir.as_os_str(),
            "project or private state location changed; reopen the store",
        )?;
        context.verify(session, &self.root_pin, &self.state_pin)?;
        let current = match &self.file_pin {
            Some(pin) => Some(context.read_pinned(pin)?),
            None => {
                conflict_unless(context.pin_existing()?.is_none(), "local review file appeared; reopen the store")?;
                None
            }
        };
        let same = match (&self.file, &current) {
            (None, None) => true,
            (Some(before), Some(current)) => current.matches(before),
            _ => false,
        };
        conflict_unless(same, "local review file changed; reopen the store")?;
        context.verify(session, &self.root_pin, &self.state_pin)?;
        Ok((context, current))
    }

    /// Revalidate the actual pinned store for a prospective checked read or preview.
    /// The final publication separately repeats this check before replacement.
    pub(super) fn verify_current(&self, session: &Session) -> StoreResult<()> {
        self.revalidate(session).map(|_| ())
    }

    /// Explicitly publish a previously prepared upgrade. The exact old raw list is
    /// backed up and checked before any replacement. A live engine acceptance receipt
    /// cannot be migrated; the UI adapter also rejects its own live UI receipt.
    pub fn publish_upgrade(mut self, session: &Session, plan: UpgradePlan) -> StoreResult<Publication> {
        conflict_unless(session.last_review_receipt.is_none(), "finish the live local review acceptance before upgrading")?;
        conflict_unless(!matches!(&self.contents, StoreContents::Versioned(_)), "store is already versioned")?;
        conflict_unless(
            self.file.as_ref().map(|file| &file.bytes) == plan.before.as_ref() && plan.after.root.as_os_str() == self.root.as_os_str(),
            "upgrade plan does not match this exact legacy snapshot",
        )?;
        let bytes = encode_local(&plan.after)?;
        let (context, before) = self.revalidate(session)?;
        // Release the original CheckedFile's additional identity handle before a
        // Windows rename. Keep file_pin through backup and the final pinned read.
        drop(self.file.take());
        let backup = match (&before, &plan.backup_id) {
            (Some(old), Some(id)) => {
                wire::validate_id(id)?;
                let backup_name = format!("{}.legacy-{id}.bak", context.name());
                let backup_path = context.state_dir.join(&backup_name);
                let mut stage = context.directory.stage()?;
                stage.file.write_all(&old.bytes)?;
                context.verify(session, &self.root_pin, &self.state_pin)?;
                stage.publish_new(OsStr::new(&backup_name)).map_err(|error| {
                    StoreError::Io(io::Error::other(format!("legacy backup not verified; local store was not replaced: {error}")))
                })?;
                #[cfg(test)]
                if self.fail_backup_readback {
                    return Err(StoreError::Io(io::Error::other("injected legacy backup readback failure; store was not replaced")));
                }
                let verified = context.directory.read(OsStr::new(&backup_name), wire::MAX_PACKET_BYTES as u64)?;
                require(verified.bytes == old.bytes, "legacy backup differs from original bytes; store was not replaced")?;
                context.verify(session, &self.root_pin, &self.state_pin)?;
                Some(backup_path)
            }
            (None, None) => None,
            _ => return Err(StoreError::Invalid("upgrade backup does not match the prior store")),
        };
        self.publish(session, context, before, bytes, plan.after, backup)
    }

    /// Publish only an opaque pure plan prepared against this exact versioned state.
    /// A no-op is revalidated but does not rewrite the file. No generic whole-list save.
    pub fn publish_merge(mut self, session: &Session, plan: MergePlan) -> StoreResult<Publication> {
        let StoreContents::Versioned(current) = &self.contents else { return Err(StoreError::Conflict("upgrade review store before merging")) };
        conflict_unless(
            current.as_ref() == &plan.before && plan.after.root.as_os_str() == self.root.as_os_str(),
            "merge plan does not match the checked local store",
        )?;
        let bytes = encode_local(&plan.after)?;
        let (context, before) = self.revalidate(session)?;
        if !plan.changed() {
            return Ok(Publication::Unchanged);
        }
        drop(self.file.take());
        self.publish(session, context, before, bytes, plan.after, None)
    }

    fn publish(
        self,
        session: &Session,
        context: Context,
        before: Option<CheckedFile>,
        bytes: Vec<u8>,
        desired: LocalState,
        backup: Option<PathBuf>,
    ) -> StoreResult<Publication> {
        let name = context.name();
        let mut stage = context.directory.stage()?;
        stage.file.write_all(&bytes)?;
        if let Some(old) = &before {
            stage.file.set_permissions(old.permissions.clone())?;
        }
        context.verify(session, &self.root_pin, &self.state_pin)?;
        // Stage::replace performs its own checked pre-rename byte/identity comparison
        // and post-rename verification. Non-exchange platforms have a check-to-rename
        // race, not a cross-process CAS. Missing stores use no-clobber publication.
        let uncertain = |message: String| {
            // Best-effort checked reload of the SAME pinned location, never retry
            // the rename or claim durability even if we observe the proposed bytes.
            // If the root/directory/lock is no longer the checked identity, refuse
            // to inspect a replacement state location.
            let observed = (|| -> StoreResult<&'static str> {
                context.verify(session, &self.root_pin, &self.state_pin)?;
                let Some(after) = context.read()? else { return Ok("checked reload currently sees no store") };
                let parsed = decode_local(&after.bytes, &self.root)?;
                if after.bytes == bytes && matches!(parsed, StoreContents::Versioned(ref state) if state.as_ref() == &desired) {
                    Ok("checked reload currently observes proposed state, durability not established")
                } else {
                    Ok("checked reload currently observes a different valid state")
                }
            })()
            .unwrap_or("checked reload unavailable or unsafe");
            let message = format!("{message}; {observed}");
            StoreError::Uncertain(match &backup {
                Some(path) => format!("{message}; verified legacy backup retained at {}", path.display()),
                None => message,
            })
        };
        if let Some(before) = before {
            // Recheck the live old descriptor after all backup/staging work. On
            // Unix the retained descriptor prevents reuse even if its name was
            // unlinked. Windows may refuse a rename with an extra destination
            // handle: release that pin only after this final pinned comparison,
            // leaving Stage's freshly checked handle and final rechecks in place.
            let pin = self.file_pin.as_ref().ok_or(StoreError::Invalid("missing existing review file identity pin"))?;
            let final_before = context.read_pinned(pin)?;
            conflict_unless(final_before.matches(&before), "local review file changed during publication; reopen the store")?;
            context.verify(session, &self.root_pin, &self.state_pin)?;
            drop(before);
            #[cfg(windows)]
            drop(self.file_pin);
            let outcome = stage.replace(OsStr::new(&name), final_before, &bytes, wire::MAX_PACKET_BYTES as u64)?;
            if !outcome.committed || outcome.warning.is_some() {
                return Err(uncertain(outcome.warning.unwrap_or_else(|| "replacement could not be verified".into())));
            }
        } else {
            require(self.file_pin.is_none(), "unexpected identity pin for a previously missing review file")?;
            stage.publish_new(OsStr::new(&name)).map_err(|error| uncertain(format!("new store publication not verified: {error}")))?;
        }
        #[cfg(test)]
        if self.fail_after_publish {
            return Err(uncertain("injected post-publication readback failure".into()));
        }
        let verified = (|| {
            context.verify(session, &self.root_pin, &self.state_pin)?;
            let after = context.read()?.ok_or(StoreError::Invalid("published store could not be read"))?;
            require(after.bytes == bytes, "published store differs from staged bytes")?;
            let StoreContents::Versioned(parsed) = decode_local(&after.bytes, &self.root)? else {
                return Err(StoreError::Invalid("readback is not a versioned local store"));
            };
            require(parsed.as_ref() == &desired, "readback differs from validated local state")?;
            Ok::<_, StoreError>(())
        })();
        verified.map_err(|error| uncertain(error.to_string()))?;
        // A consumed plan/snapshot cannot be blindly retried; any later action needs
        // a freshly loaded checked store and new confirmation.
        Ok(Publication::Published { backup })
    }
}

#[cfg(test)]
pub(super) fn test_name(root: &Path) -> String {
    comments_name(root)
}
