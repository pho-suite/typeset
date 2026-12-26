//! FP4b2-R2a internal, read-only authority for an already-rendered ordinary
//! graphic in the direct root-main LaTeX context. No path replacement,
//! import, save, compiler, new JSON/MCP command or asset lookup fallback.
use crate::{FileKind, Session, review_exchange::source_digest, table_boundary::VisualEditActivation};
use std::{io, ops::Range, sync::atomic::AtomicBool};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct VisualAssetScope {
    /// Exact physical line excludes LF and includes indentation/comment/CR.
    pub graphic_line: Range<usize>,
    pub command_start: usize,
    pub path_range: Range<usize>,
    pub path: String,
    pub detokenized: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ExactAssetContext {
    pub revision: u64,
    pub activation: VisualEditActivation,
    pub source_digest: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ExactAssetRequest {
    pub context: ExactAssetContext,
    pub scope: VisualAssetScope,
}

/// Read-free lexical data, not authorization. No feature is certified on a
/// platform without the complete exact regular-file/mount proof.
pub fn visual_asset_scopes(source: &str) -> Vec<VisualAssetScope> {
    if cfg!(target_os = "linux") { crate::structures::figure_asset::runtime_scopes(source) } else { Vec::new() }
}

fn unavailable() -> io::Error {
    io::Error::other("Exact figure unavailable; the indexed asset or its checked context changed.")
}

#[derive(Clone)]
pub struct ExactAssetPin {
    #[cfg(target_os = "linux")]
    inner: std::sync::Arc<linux::PinnedAsset>,
}

impl Session {
    /// Classify the new route from the current source context alone. Once it
    /// is exact, a missing/changed pin never switches back to legacy resolve.
    pub fn exact_graphic_context_enabled(&self) -> bool {
        cfg!(target_os = "linux")
            && self.project.as_ref().zip(self.active_document()).is_some_and(|(project, doc)| {
                FileKind::from_path(&doc.path) == FileKind::Tex && doc.path == project.main() && project.main().parent() == Some(project.root())
            })
    }

    /// Revalidate source generation and exact lexical scope before granting
    /// any read or publishing a result. R2a never authorizes detokenize.
    fn exact_asset_current(&self, request: &ExactAssetRequest) -> bool {
        self.exact_graphic_context_enabled()
            && !request.scope.detokenized
            && self.revision() == request.context.revision
            && self.visual_edit_activation() == request.context.activation
            && self.active_document().is_some_and(|doc| {
                doc.text.len() <= 256 * 1024
                    && !self.has_pending_draft(&doc.path)
                    && source_digest(doc.text.as_bytes()) == request.context.source_digest
                    && visual_asset_scopes(&doc.text).contains(&request.scope)
            })
    }

    /// Pin precisely the indexed file selected by the original rendered
    /// line. The returned token can only read that descriptor.
    pub fn pin_exact_graphic(&self, request: &ExactAssetRequest) -> io::Result<ExactAssetPin> {
        if !self.exact_asset_current(request) {
            return Err(unavailable());
        }
        #[cfg(target_os = "linux")]
        {
            linux::pin(self, request).map(|inner| ExactAssetPin { inner: std::sync::Arc::new(inner) })
        }
        #[cfg(not(target_os = "linux"))]
        {
            Err(unavailable())
        }
    }

    /// Current source and indexed file membership are checked again before
    /// the exact worker result can enter the texture cache.
    pub fn verify_exact_graphic(&self, request: &ExactAssetRequest, pin: &ExactAssetPin) -> io::Result<()> {
        if !self.exact_asset_current(request) {
            return Err(unavailable());
        }
        #[cfg(target_os = "linux")]
        {
            pin.inner.verify_session(self, request)
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = pin;
            Err(unavailable())
        }
    }
}

impl ExactAssetPin {
    /// Worker-side bounded positional read of the same pinned regular
    /// descriptor, with exact path/stamp checks before and after.
    pub fn read_bytes(&self, cancelled: &AtomicBool) -> io::Result<Vec<u8>> {
        #[cfg(target_os = "linux")]
        {
            self.inner.read_bytes(cancelled)
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = cancelled;
            Err(unavailable())
        }
    }
}

#[cfg(target_os = "linux")]
mod linux {
    use super::*;
    use crate::history_io::{AssetFileStamp, Directory, RootIdentity};
    use std::{
        ffi::{OsStr, OsString},
        fs::{self, File},
        os::unix::fs::MetadataExt,
        path::{Component, Path, PathBuf},
        sync::atomic::Ordering,
    };

    const LIMIT: u64 = 32 * 1024 * 1024;

    pub(super) struct PinnedAsset {
        request: ExactAssetRequest,
        root: PathBuf,
        root_pin: File,
        mount: u64,
        relative: PathBuf,
        indexed_path: PathBuf,
        file_name: OsString,
        // Retain each directory identity, not merely an inode number that can
        // be recycled if the original ancestor disappears.
        ancestors: Vec<RootIdentity>,
        file: RootIdentity,
        stamp: AssetFileStamp,
    }

    fn project_private_overlap(session: &Session, root: &Path) -> io::Result<()> {
        let mut protected = Vec::new();
        if let Some(directory) = &session.recovery_dir {
            protected.push(directory.as_path());
            if let Some(parent) = directory.parent() {
                protected.push(parent);
            }
        }
        if let Some(directory) = &session.history_base {
            protected.push(directory.as_path());
        }
        // These are the configured, known private application roots only.
        // Never walk or read their contents.
        for path in protected {
            let overlaps = |private: &Path| private.starts_with(root) || root.starts_with(private);
            if !path.is_absolute() || overlaps(path) {
                return Err(unavailable());
            }
            match path.canonicalize() {
                Ok(canonical) if overlaps(&canonical) => return Err(unavailable()),
                Ok(_) => (),
                Err(error) if error.kind() == io::ErrorKind::NotFound => (),
                Err(_) => return Err(unavailable()),
            }
        }
        Ok(())
    }

    fn indexed_path(session: &Session, request: &ExactAssetRequest) -> io::Result<PathBuf> {
        let project = session.project.as_ref().ok_or_else(unavailable)?;
        let relative = Path::new(&request.scope.path);
        // The lexical parser already proved safe spelling. Retain an
        // independent explicit index/ignored-path boundary for the reader.
        if relative.components().any(|part| {
            !matches!(part, Component::Normal(name)
            if name.to_str().is_some_and(|part| !part.starts_with('.')
                && !matches!(part.to_ascii_lowercase().as_str(), "target" | "node_modules" | "_minted")))
        }) || relative.file_name().and_then(OsStr::to_str).is_none_or(pho_typeset_project::is_build_artifact)
            || relative
                .extension()
                .and_then(OsStr::to_str)
                .is_none_or(|ext| !matches!(ext, "png" | "jpg" | "jpeg" | "pdf" | "PNG" | "JPG" | "JPEG" | "PDF"))
        {
            return Err(unavailable());
        }
        let expected = project.root().join(relative);
        let mut candidates = project.files().iter().filter(|file| file.relative == request.scope.path);
        let file = candidates.next().ok_or_else(unavailable)?;
        if candidates.next().is_some() || file.kind != FileKind::Image || file.path != expected {
            return Err(unavailable());
        }
        project_private_overlap(session, project.root())?;
        if session.last_good_pdf().is_some_and(|pdf| pdf == expected) {
            return Err(unavailable());
        }
        Ok(expected)
    }

    fn not_current_pdf(session: &Session, stamp: AssetFileStamp) -> io::Result<()> {
        if let Some(pdf) = session.last_good_pdf() {
            match fs::metadata(pdf) {
                Ok(meta) if (meta.dev(), meta.ino()) == (stamp.dev, stamp.ino) => return Err(unavailable()),
                Ok(_) => (),
                Err(error) if error.kind() == io::ErrorKind::NotFound => (),
                Err(_) => return Err(unavailable()),
            }
        }
        Ok(())
    }

    fn checked_ancestor(dir: &Directory, name: &OsStr, mount: u64) -> io::Result<Directory> {
        dir.verify_asset_name(name)?;
        let next = dir.subdirectory(Path::new(name))?;
        if next.copy_directory_identity()?.2 != mount {
            return Err(unavailable());
        }
        Ok(next)
    }

    pub(super) fn pin(session: &Session, request: &ExactAssetRequest) -> io::Result<PinnedAsset> {
        let indexed_path = indexed_path(session, request)?;
        let root = session.project.as_ref().ok_or_else(unavailable)?.root().to_owned();
        let root_pin = session.review_root_pin.as_ref().ok_or_else(unavailable)?.try_clone()?;
        let relative = PathBuf::from(&request.scope.path);
        let parent = relative.parent().ok_or_else(unavailable)?;
        let file_name = relative.file_name().ok_or_else(unavailable)?.to_owned();
        let mut dir = Directory::open(&root)?;
        dir.verify_file_identity(&root_pin)?;
        let mount = crate::project_copy::whole_mount(&dir).map_err(|_| unavailable())?;
        let mut ancestors = Vec::new();
        for part in parent.components() {
            let Component::Normal(name) = part else { return Err(unavailable()) };
            dir = checked_ancestor(&dir, name, mount)?;
            ancestors.push(dir.pin_identity()?);
        }
        dir.verify_asset_name(&file_name)?;
        let file = dir.pin_regular(&file_name)?;
        let stamp = file.asset_stamp(mount, LIMIT)?;
        not_current_pdf(session, stamp)?;
        let pin = PinnedAsset { request: request.clone(), root, root_pin, mount, relative, indexed_path, file_name, ancestors, file, stamp };
        pin.verify_session(session, request)?;
        Ok(pin)
    }

    impl PinnedAsset {
        fn verify_path(&self) -> io::Result<()> {
            let mut dir = Directory::open(&self.root)?;
            dir.verify_file_identity(&self.root_pin)?;
            if dir.copy_directory_identity()?.2 != self.mount {
                return Err(unavailable());
            }
            let parent = self.relative.parent().ok_or_else(unavailable)?;
            let mut pins = self.ancestors.iter();
            for part in parent.components() {
                let Component::Normal(name) = part else { return Err(unavailable()) };
                dir = checked_ancestor(&dir, name, self.mount)?;
                dir.verify_identity(pins.next().ok_or_else(unavailable)?)?;
            }
            if pins.next().is_some() {
                return Err(unavailable());
            }
            dir.verify_asset_pin(&self.file_name, &self.file)?;
            if self.file.asset_stamp(self.mount, LIMIT)? != self.stamp {
                return Err(unavailable());
            }
            Ok(())
        }

        pub(super) fn verify_session(&self, session: &Session, request: &ExactAssetRequest) -> io::Result<()> {
            if &self.request != request
                || session.project.as_ref().is_none_or(|project| project.root() != self.root)
                || indexed_path(session, request)? != self.indexed_path
            {
                return Err(unavailable());
            }
            not_current_pdf(session, self.stamp)?;
            self.verify_path()
        }

        pub(super) fn read_bytes(&self, cancelled: &AtomicBool) -> io::Result<Vec<u8>> {
            if cancelled.load(Ordering::Relaxed) {
                return Err(unavailable());
            }
            self.verify_path()?;
            let bytes = self.file.read_asset_at(self.stamp, self.mount, LIMIT, cancelled)?;
            self.verify_path()?;
            if cancelled.load(Ordering::Relaxed) {
                return Err(unavailable());
            }
            Ok(bytes)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_asset_lexical_owner_raw_utf8_crlf_and_duplicate_scopes() {
        let first = "  \\includegraphics[width=\\linewidth]{figs/pic.png} % keep\r\n";
        let second = "  \\includegraphics{\\detokenize{figs/pic_2.PNG}} % other\r\n";
        let source = format!(
            "Ngoài\r\n\\begin{{document}}\r\n{first}\\begin{{figure}}\r\n{second}  \\caption{{Old}}\r\n\\end{{figure}}\r\n{first}\\end{{document}}\r\n"
        );
        let scopes = visual_asset_scopes(&source);
        if !cfg!(target_os = "linux") {
            assert!(scopes.is_empty());
            assert!(!Session::default().exact_graphic_context_enabled());
            return;
        }
        assert_eq!(scopes.len(), 3);
        for scope in &scopes {
            assert_eq!(&source[scope.path_range.clone()], scope.path);
            assert!(source[scope.graphic_line.clone()].ends_with('\r'));
            assert_eq!(&source[scope.command_start..scope.command_start + "\\includegraphics".len()], "\\includegraphics");
        }
        assert_eq!(scopes[0].path, scopes[2].path);
        assert_ne!(scopes[0].graphic_line, scopes[2].graphic_line);
        assert_eq!(&source[scopes[0].graphic_line.clone()], first.trim_end_matches('\n'));
        assert!(!scopes[0].detokenized && scopes[1].detokenized && !scopes[2].detokenized);
        assert_eq!(scopes[1].path, "figs/pic_2.PNG");
    }

    #[test]
    fn exact_asset_lexical_owner_refuses_hidden_nested_or_unsupported_source() {
        let graphic = "\\includegraphics{figs/pic.png}\n";
        let controls = [
            format!("\\begin{{center}}\n{graphic}\\end{{center}}\n"),
            format!("\\begin{{figure*}}\n{graphic}\\caption{{Old}}\n\\end{{figure*}}\n"),
            format!("\\begin{{figure}}\n{graphic}{graphic}\\caption{{Old}}\n\\end{{figure}}\n"),
            format!("\\begin{{verbatim}}\n{graphic}\\end{{verbatim}}\n"),
            format!("\\begin{{document}}\nText\n\\end{{document}}\n{graphic}"),
            format!("\\foo{{\n{graphic}}}"),
            format!("\\verb|unclosed\n{graphic}"),
            format!("% {graphic}"),
            format!("\\includegraphics{{../outside.png}}\n{graphic}"),
            format!("\\iffalse\n{graphic}\\fi\n"),
        ];
        for text in controls {
            assert!(visual_asset_scopes(&text).is_empty(), "{text}");
        }
        for text in [
            "\\includegraphics{figs/pic.pNg}\n",
            "\\includegraphics{figs/pic}\n",
            "\\includegraphics{figs/pic_2.png}\n",
            "\\includegraphics[angle=5]{figs/pic.png}\n",
            "\\includegraphics*{figs/pic.png}\n",
        ] {
            assert!(visual_asset_scopes(text).is_empty(), "{text}");
        }
    }

    #[cfg(target_os = "linux")]
    mod linux_tests {
        use super::*;
        use std::{
            fs,
            path::{Path, PathBuf},
            sync::atomic::Ordering,
        };
        const SOURCE: &str = "\\begin{document}\n\\includegraphics{figs/pic.png}\n\\end{document}\n";

        fn request(session: &Session) -> ExactAssetRequest {
            let doc = session.active_document().unwrap();
            ExactAssetRequest {
                context: ExactAssetContext {
                    revision: session.revision(),
                    activation: session.visual_edit_activation(),
                    source_digest: source_digest(doc.text.as_bytes()),
                },
                scope: visual_asset_scopes(&doc.text).remove(0),
            }
        }

        fn fixture(source: &str, files: &[(&str, &[u8])]) -> (tempfile::TempDir, PathBuf, Session) {
            let outer = tempfile::tempdir().unwrap();
            let root = outer.path().join("project");
            fs::create_dir(&root).unwrap();
            fs::write(root.join("main.tex"), source).unwrap();
            for (name, bytes) in files {
                let path = root.join(name);
                fs::create_dir_all(path.parent().unwrap()).unwrap();
                fs::write(path, bytes).unwrap();
            }
            let mut session = Session::default();
            session.open_project(&root).unwrap();
            assert_eq!(session.active_document().unwrap().path, root.join("main.tex"));
            assert!(session.exact_graphic_context_enabled());
            (outer, root, session)
        }

        #[test]
        fn exact_asset_same_descriptor_and_source_generation_read_only() {
            let (_outer, root, mut session) =
                fixture(SOURCE, &[("figs/pic.png", b"synthetic"), ("figs/pic.jpg", b"alternative"), ("other.tex", SOURCE.as_bytes())]);
            let req = request(&session);
            let pin = session.pin_exact_graphic(&req).unwrap();
            let cancelled = AtomicBool::new(false);
            // Independent worker reads do not share a seek cursor.
            let second = pin.clone();
            std::thread::scope(|scope| {
                let a = scope.spawn(|| pin.read_bytes(&cancelled).unwrap());
                let b = scope.spawn(|| second.read_bytes(&cancelled).unwrap());
                assert_eq!(a.join().unwrap(), b"synthetic");
                assert_eq!(b.join().unwrap(), b"synthetic");
            });
            assert!(session.verify_exact_graphic(&req, &pin).is_ok());
            cancelled.store(true, Ordering::Relaxed);
            assert!(pin.read_bytes(&cancelled).is_err());
            assert_eq!(session.revision(), req.context.revision);
            assert!(!session.active_document().unwrap().dirty);
            assert_eq!(fs::read_to_string(root.join("main.tex")).unwrap(), SOURCE);
            session.open_file(root.join("other.tex")).unwrap();
            assert!(!session.exact_graphic_context_enabled());
            assert!(session.verify_exact_graphic(&req, &pin).is_err());
            session.open_file(root.join("main.tex")).unwrap();
            assert!(session.exact_graphic_context_enabled());
            assert_ne!(req.context.activation, session.visual_edit_activation());
            assert!(session.pin_exact_graphic(&req).is_err());
            assert!(session.verify_exact_graphic(&request(&session), &pin).is_err());
        }

        #[test]
        fn exact_asset_missing_unindexed_case_and_other_extension_never_substitute() {
            let (_outer, root, session) = fixture(SOURCE, &[("figs/pic.jpg", b"do not read"), ("figs/PIC.PNG", b"case alias")]);
            let req = request(&session);
            assert!(session.pin_exact_graphic(&req).is_err());
            fs::write(root.join("figs/pic.png"), b"new unindexed").unwrap();
            assert!(session.pin_exact_graphic(&req).is_err());
            let (_outer, root, session) = fixture(SOURCE, &[("figs/pic.png", b"original"), ("figs/pic.jpg", b"alternative")]);
            let req = request(&session);
            let pin = session.pin_exact_graphic(&req).unwrap();
            fs::rename(root.join("figs/pic.png"), root.join("figs/pic.PNG")).unwrap();
            assert!(pin.read_bytes(&AtomicBool::new(false)).is_err());
            assert!(session.pin_exact_graphic(&req).is_err());
        }

        #[test]
        fn exact_asset_inode_metadata_ancestor_and_root_replacement_refuse() {
            for attack in 0..4 {
                let (outer, root, session) = fixture(SOURCE, &[("figs/pic.png", b"original")]);
                let req = request(&session);
                let pin = session.pin_exact_graphic(&req).unwrap();
                let file = root.join("figs/pic.png");
                match attack {
                    0 => {
                        fs::rename(&file, root.join("figs/old.png")).unwrap();
                        fs::write(&file, b"original").unwrap(); // Same bytes, another inode.
                    }
                    1 => fs::write(&file, b"changed bytes").unwrap(), // Same inode, stale metadata.
                    2 => {
                        // Even moving the original inode into a replacement
                        // directory must not preserve ancestor authority.
                        fs::rename(root.join("figs"), root.join("old-figs")).unwrap();
                        fs::create_dir(root.join("figs")).unwrap();
                        fs::rename(root.join("old-figs/pic.png"), &file).unwrap();
                    }
                    _ => {
                        fs::rename(&root, outer.path().join("old-project")).unwrap();
                        fs::create_dir_all(root.join("figs")).unwrap();
                        fs::write(root.join("main.tex"), SOURCE).unwrap();
                        fs::write(&file, b"original").unwrap();
                    }
                }
                assert!(pin.read_bytes(&AtomicBool::new(false)).is_err(), "attack {attack}");
                assert!(session.verify_exact_graphic(&req, &pin).is_err(), "attack {attack}");
            }
        }

        #[test]
        fn exact_asset_file_and_ancestor_links_hardlinks_and_size_refuse() {
            for attack in 0..4 {
                let (outer, root, session) = fixture(SOURCE, &[("figs/pic.png", b"original")]);
                let req = request(&session);
                let pin = session.pin_exact_graphic(&req).unwrap();
                let file = root.join("figs/pic.png");
                let outside = outer.path().join("outside.png");
                fs::write(&outside, b"outside").unwrap();
                match attack {
                    0 => {
                        fs::remove_file(&file).unwrap();
                        std::os::unix::fs::symlink(&outside, &file).unwrap();
                    }
                    1 => {
                        fs::rename(root.join("figs"), outer.path().join("other")).unwrap();
                        std::os::unix::fs::symlink(outer.path().join("other"), root.join("figs")).unwrap();
                    }
                    2 => fs::hard_link(&file, root.join("figs/alias.png")).unwrap(),
                    _ => fs::OpenOptions::new().write(true).open(&file).unwrap().set_len(32 * 1024 * 1024 + 1).unwrap(),
                }
                assert!(session.pin_exact_graphic(&req).is_err(), "attack {attack}");
                assert!(pin.read_bytes(&AtomicBool::new(false)).is_err(), "attack {attack}");
            }
        }

        #[test]
        fn exact_asset_current_pdf_private_ignored_and_detokenize_refuse() {
            let text = SOURCE.replace("figs/pic.png", "figs/pic.pdf");
            let (_outer, root, mut session) = fixture(&text, &[("figs/pic.pdf", b"synthetic PDF")]);
            let req = request(&session);
            let pin = session.pin_exact_graphic(&req).unwrap();
            session.last_good_pdf = Some(root.join("figs/pic.pdf"));
            assert!(session.pin_exact_graphic(&req).is_err());
            assert!(session.verify_exact_graphic(&req, &pin).is_err());
            let text = SOURCE.replace("figs/pic.png", "target/pic.png");
            let (_outer, _root, session) = fixture(&text, &[("target/pic.png", b"build output")]);
            assert!(session.pin_exact_graphic(&request(&session)).is_err());
            let text = SOURCE.replace("figs/pic.png", "\\detokenize{figs/pic.png}");
            let (_outer, _root, session) = fixture(&text, &[("figs/pic.png", b"must not read")]);
            assert!(request(&session).scope.detokenized);
            assert!(session.pin_exact_graphic(&request(&session)).is_err());
            let (_outer, root, _session) = fixture(SOURCE, &[("figs/pic.png", b"original")]);
            let mut session = Session::with_recovery(root.join("private/recovery"));
            session.open_project(&root).unwrap();
            assert!(session.pin_exact_graphic(&request(&session)).is_err());
        }

        #[test]
        fn exact_asset_named_component_and_mount_identity_checked() {
            let (_outer, root, session) = fixture(SOURCE, &[("figs/pic.png", b"original")]);
            let dir = crate::history_io::Directory::open(&root).unwrap();
            let mount = crate::project_copy::whole_mount(&dir).unwrap();
            assert!(dir.verify_asset_name(std::ffi::OsStr::new("figs")).is_ok());
            assert!(dir.verify_asset_name(std::ffi::OsStr::new("FIGS")).is_err());
            let file_dir = dir.subdirectory(Path::new("figs")).unwrap();
            let pin = file_dir.pin_regular(std::ffi::OsStr::new("pic.png")).unwrap();
            assert!(pin.asset_stamp(mount, 32 * 1024 * 1024).is_ok());
            assert!(pin.asset_stamp(mount.wrapping_add(1), 32 * 1024 * 1024).is_err());
            let req = request(&session);
            assert!(session.pin_exact_graphic(&req).is_ok());
        }
    }
}
