//! Preview/Send authority is local to a Session. A grant is a one-shot receipt,
//! not evidence that a caller outside the GUI obtained human consent.
use super::*;
use std::io::Read;

mod agent_apply;
pub(crate) use agent_apply::{AgentProposal, AgentUndo};

const SOURCE_MAX: u64 = pho_typeset_project::MAX_FILE_BYTES;
const AGENT_FILE_MAX: u64 = (ai::AGENT_MAX_FILE_CHARS * 4) as u64;

fn stale() -> EngineError {
    EngineError::Io("The AI request changed or is unavailable. Preview it again.".into())
}

fn credential_unverified() -> EngineError {
    EngineError::Io("Open AI Connection settings to verify the selected credential, then preview again.".into())
}

#[derive(PartialEq, Eq)]
pub(crate) enum Action {
    Explain(usize),
    Rewrite { start: usize, end: usize, action: String },
    Agent { prompt: String, files: Vec<String> },
}

#[derive(PartialEq, Eq)]
enum Credential {
    Env { name: &'static str, digest: String },
    Keychain(String),
    NoKey,
    Unverified,
}

// Existing settings/status actions establish this session-local receipt. No
// credential is persisted or included in the visible request descriptor.
#[derive(PartialEq, Eq)]
pub(crate) struct KeychainReceipt {
    provider: ai::Provider,
    digest: Option<String>,
}

#[derive(PartialEq, Eq)]
struct Stamp {
    len: u64,
    modified: std::time::SystemTime,
    #[cfg(unix)]
    ctime: (i64, i64),
}

impl Stamp {
    fn checked(file: &fs::File) -> Result<Self> {
        let meta = file.metadata().map_err(|_| stale())?;
        if !meta.is_file() {
            return Err(stale());
        }
        #[cfg(unix)]
        use std::os::unix::fs::MetadataExt as _;
        Ok(Self {
            len: meta.len(),
            modified: meta.modified().map_err(|_| stale())?,
            #[cfg(unix)]
            ctime: (meta.ctime(), meta.ctime_nsec()),
        })
    }
}

struct SourceReceipt {
    relative: String,
    path: PathBuf,
    file: fs::File,
    stamp: Stamp,
    open: bool,
    digest: String,
    limit: u64,
}

pub(crate) struct RequestScope {
    epoch: u64,
    revision: u64,
    active: Option<PathBuf>,
    root: PathBuf,
    main: PathBuf,
    config: ai::Config,
    diagnostic: Option<(u64, usize, Diagnostic)>,
    sources: Vec<SourceReceipt>,
}

pub(crate) struct Grant {
    token: String,
    action: Action,
    scope: RequestScope,
    credential: Credential,
    request: ai::Prepared,
    agent_sources: Vec<ai::AgentFile>,
}

#[cfg(test)]
pub(crate) struct FakeTransport {
    pub env: Option<(&'static str, String)>,
    pub stored: std::result::Result<Option<String>, String>,
    pub sent: Arc<Mutex<Vec<Value>>>,
    pub answer: String,
    pub keychain_reads: std::cell::Cell<usize>,
    pub capture_attempts: std::cell::Cell<usize>,
}

impl Session {
    pub(crate) fn ai_scope_changed(&mut self) {
        self.ai_scope_epoch = self.ai_scope_epoch.wrapping_add(1);
        self.begin_ai_preview();
    }

    pub(crate) fn begin_ai_preview(&mut self) {
        self.ai_grant = None;
        self.ai_job = None;
        self.rewrite_job = None;
        self.agent_job = None;
        self.agent_sources.clear();
        self.agent_proposal = None;
    }

    pub(crate) fn ai_read_env(&self, provider: ai::Provider) -> Option<(&'static str, String)> {
        #[cfg(test)]
        if let Some(fake) = &self.ai_fake {
            return fake.env.clone().filter(|(name, _)| provider.key_envs().contains(name));
        }
        provider.key_envs().iter().find_map(|&name| std::env::var(name).ok().filter(|key| !key.trim().is_empty()).map(|key| (name, key)))
    }

    pub(crate) fn ai_read_stored(&self, provider: ai::Provider) -> std::result::Result<Option<String>, String> {
        #[cfg(test)]
        if let Some(fake) = &self.ai_fake {
            fake.keychain_reads.set(fake.keychain_reads.get() + 1);
            return fake.stored.clone();
        }
        ai::stored_key(provider)
    }

    pub(crate) fn ai_refresh_credential_receipt(&mut self, stored: &std::result::Result<Option<String>, String>) {
        let value = stored.as_ref().ok().map(|key| KeychainReceipt {
            provider: self.ai.provider,
            digest: key.as_ref().map(|key| review_exchange::source_digest(key.as_bytes())),
        });
        if self.ai_keychain_receipt != value {
            self.ai_scope_changed();
            self.ai_keychain_receipt = value;
        }
    }

    fn preview_credential(&self) -> Credential {
        if let Some((name, key)) = self.ai_read_env(self.ai.provider) {
            return Credential::Env { name, digest: review_exchange::source_digest(key.as_bytes()) };
        }
        let Some(receipt) = self.ai_keychain_receipt.as_ref().filter(|receipt| receipt.provider == self.ai.provider) else {
            return Credential::Unverified;
        };
        match &receipt.digest {
            Some(digest) => Credential::Keychain(digest.clone()),
            None if !self.ai.provider.requires_key() => Credential::NoKey,
            None => Credential::Unverified,
        }
    }

    fn send_credential(&self, expected: &Credential) -> Result<Option<String>> {
        let env = self.ai_read_env(self.ai.provider);
        match expected {
            Credential::Env { name, digest } => {
                let Some((actual_name, key)) = env else { return Err(credential_unverified()) };
                if actual_name != *name || review_exchange::source_digest(key.as_bytes()) != *digest {
                    return Err(credential_unverified());
                }
                Ok(Some(key))
            }
            Credential::Keychain(expected) if env.is_none() => {
                let key = self.ai_read_stored(self.ai.provider).map_err(|_| credential_unverified())?.ok_or_else(credential_unverified)?;
                if review_exchange::source_digest(key.as_bytes()) != *expected {
                    return Err(credential_unverified());
                }
                Ok(Some(key))
            }
            Credential::NoKey if env.is_none() && !self.ai.provider.requires_key() => {
                if self.ai_read_stored(self.ai.provider).map_err(|_| credential_unverified())?.is_some() {
                    return Err(credential_unverified());
                }
                Ok(None)
            }
            _ => Err(credential_unverified()),
        }
    }

    fn capture_ai_source(&self, relative: &str, limit: u64) -> Result<(SourceReceipt, String)> {
        #[cfg(test)]
        if let Some(fake) = &self.ai_fake {
            fake.capture_attempts.set(fake.capture_attempts.get() + 1);
        }
        let project = self.project.as_ref().ok_or(EngineError::NoProject)?;
        let path = review_source::indexed_path(project, relative).map_err(|_| stale())?;
        if self.has_pending_draft(&path) {
            return Err(EngineError::PendingRecovery);
        }
        let root = history_io::Directory::open(project.root()).map_err(|_| stale())?;
        root.verify_file_identity(self.review_root_pin.as_ref().ok_or_else(stale)?).map_err(|_| stale())?;
        let relative_path = path.strip_prefix(project.root()).map_err(|_| stale())?;
        let parent = root.subdirectory(relative_path.parent().ok_or_else(stale)?).map_err(|_| stale())?;
        let name = path.file_name().ok_or_else(stale)?;
        let file = parent.open_regular(name).map_err(|_| stale())?;
        let stamp = Stamp::checked(&file)?;
        let document = self.documents.iter().find(|document| document.path == path);
        let text = if let Some(document) = document.filter(|doc| doc.dirty) {
            if document.text.len() as u64 > limit || stamp.len > SOURCE_MAX {
                return Err(stale());
            }
            document.text.clone()
        } else {
            if stamp.len > limit {
                return Err(stale());
            }
            let mut bytes = Vec::new();
            (&file).take(limit + 1).read_to_end(&mut bytes).map_err(|_| stale())?;
            if bytes.len() as u64 != stamp.len {
                return Err(stale());
            }
            let text = String::from_utf8(bytes).map_err(|_| stale())?;
            if document.is_some_and(|doc| doc.text != text) {
                return Err(stale());
            }
            text
        };
        if Stamp::checked(&file)? != stamp {
            return Err(stale());
        }
        parent.verify_regular_handle(name, &file).map_err(|_| stale())?;
        root.verify_file_identity(self.review_root_pin.as_ref().ok_or_else(stale)?).map_err(|_| stale())?;
        let receipt = SourceReceipt {
            relative: relative.into(),
            path,
            file,
            stamp,
            open: document.is_some(),
            digest: review_exchange::source_digest(text.as_bytes()),
            limit,
        };
        Ok((receipt, text))
    }

    fn make_ai_scope(&self, sources: Vec<SourceReceipt>, diagnostic: Option<(u64, usize, Diagnostic)>) -> Result<RequestScope> {
        let project = self.project.as_ref().ok_or(EngineError::NoProject)?;
        self.review_project_guard().map_err(|_| stale())?;
        Ok(RequestScope {
            epoch: self.ai_scope_epoch,
            revision: self.revision,
            active: self.active_document().map(|doc| doc.path.clone()),
            root: project.root().into(),
            main: project.main().into(),
            config: self.ai.clone(),
            diagnostic,
            sources,
        })
    }

    fn ai_scope_matches(&self, scope: &RequestScope) -> bool {
        self.ai_scope_epoch == scope.epoch
            && self.revision == scope.revision
            && self.active_document().map(|doc| &doc.path) == scope.active.as_ref()
            && self.ai == scope.config
            && self.project.as_ref().is_some_and(|p| p.root() == scope.root && p.main() == scope.main)
            && scope.diagnostic.as_ref().is_none_or(|(generation, index, diagnostic)| {
                *generation == self.ai_diagnostic_epoch && self.diagnostics.get(*index) == Some(diagnostic)
            })
    }

    fn check_ai_scope(&self, scope: &RequestScope) -> Result<()> {
        if !self.ai_scope_matches(scope) {
            return Err(stale());
        }
        for receipt in &scope.sources {
            let (current, _) = self.capture_ai_source(&receipt.relative, receipt.limit)?;
            if current.path != receipt.path
                || current.stamp != receipt.stamp
                || current.open != receipt.open
                || current.digest != receipt.digest
                || !history_io::same_regular_handle(&current.file, &receipt.file).unwrap_or(false)
            {
                return Err(stale());
            }
        }
        Ok(())
    }

    fn ai_grant_preview(
        &mut self,
        action: Action,
        scope: RequestScope,
        system: &str,
        content: String,
        agent_sources: Vec<ai::AgentFile>,
    ) -> Result<Value> {
        let request = ai::prepare(&self.ai, system, &content).map_err(EngineError::Io)?;
        let credential = self.preview_credential();
        let mut random = [0u8; 16];
        getrandom::fill(&mut random).map_err(|_| EngineError::Io("could not prepare AI preview".into()))?;
        let token: String = random.iter().map(|byte| format!("{byte:02x}")).collect();
        let wire = request.visible();
        let credential_state = match &credential {
            Credential::Env { .. } => "environment",
            Credential::Keychain(_) => "keychain",
            Credential::NoKey => "none",
            Credential::Unverified => "unverified",
        };
        // The full non-secret HTTP descriptor is visible, including exact
        // system/user contents and provider-specific fallback/options.
        let display = serde_json::to_string_pretty(&wire).map_err(|_| stale())?;
        let value = json!({
            "grant": token, "provider": self.ai.provider.label(), "model": self.ai.model,
            "content": content, "wire": wire, "preview": display, "credential": credential_state,
            "endpoint": self.ai.endpoint(), "system": system,
            "files": agent_sources.iter().map(|file| file.relative.as_str()).collect::<Vec<_>>(),
        });
        self.ai_grant = Some(Grant { token, action, scope, credential, request, agent_sources });
        Ok(value)
    }

    pub(crate) fn preview_ai_explain(&mut self, index: usize) -> Result<Value> {
        self.begin_ai_preview();
        let diagnostic = self.diagnostics.get(index).cloned().ok_or_else(stale)?;
        let project = self.project.as_ref().ok_or(EngineError::NoProject)?;
        let path = diagnostic.absolute_file(project.root()).ok_or_else(stale)?;
        let relative = project.relative(&path);
        let (receipt, text) = self.capture_ai_source(&relative, SOURCE_MAX)?;
        let line = assist::source_line(&text, diagnostic.line.unwrap_or(1));
        let content = ai::preview(&diagnostic, &relative, &line);
        let scope = self.make_ai_scope(vec![receipt], Some((self.ai_diagnostic_epoch, index, diagnostic)))?;
        self.ai_grant_preview(Action::Explain(index), scope, ai::EXPLANATION_SYSTEM, content, Vec::new())
    }

    pub(crate) fn preview_ai_rewrite(&mut self, start: usize, end: usize, action: &str) -> Result<Value> {
        self.begin_ai_preview();
        let relative = self.active_document().ok_or(EngineError::NoProject)?.relative.clone();
        let (receipt, _) = self.capture_ai_source(&relative, SOURCE_MAX)?;
        let (path, kind, original) = self.rewrite_source(start, end)?;
        if receipt.path != path {
            return Err(stale());
        }
        let content = rewrite::preview(kind, action, &original).map_err(EngineError::Io)?;
        let scope = self.make_ai_scope(vec![receipt], None)?;
        let mut value =
            self.ai_grant_preview(Action::Rewrite { start, end, action: action.into() }, scope, ai::REWRITE_SYSTEM, content, Vec::new())?;
        value["original"] = json!(original);
        value["action"] = json!(action);
        Ok(value)
    }

    pub(crate) fn preview_ai_agent(&mut self, prompt: &str, files: &[String]) -> Result<Value> {
        self.begin_ai_preview();
        let prompt = Self::agent_prompt(prompt, "ai.agent.preview")?;
        if files.is_empty() || files.len() > ai::AGENT_MAX_FILES {
            return Err(EngineError::Io(format!("select between 1 and {} source files", ai::AGENT_MAX_FILES)));
        }
        let mut seen = std::collections::BTreeSet::new();
        // Check every selected entry against the existing index, before
        // opening even the first source. A disallowed mixed selection must
        // not read any selected source, including an otherwise valid one.
        let project = self.project.as_ref().ok_or(EngineError::NoProject)?;
        let mut selected = Vec::with_capacity(files.len());
        for relative in files {
            if !seen.insert(relative.as_str()) {
                return Err(EngineError::Io("select each file once".into()));
            }
            let path = review_source::indexed_path(project, relative).map_err(|_| stale())?;
            let kind = project.files().iter().find(|file| file.path == path).ok_or_else(stale)?.kind;
            if !matches!(kind, FileKind::Tex | FileKind::Typst) {
                return Err(EngineError::Io("select LaTeX or Typst source files from this project".into()));
            }
            selected.push((relative, kind));
        }
        let mut total = 0usize;
        let mut sources = Vec::with_capacity(files.len());
        let mut receipts = Vec::with_capacity(files.len());
        for (relative, kind) in selected {
            let (receipt, text) = self.capture_ai_source(relative, AGENT_FILE_MAX)?;
            let chars = text.chars().count();
            total += chars;
            if chars > ai::AGENT_MAX_FILE_CHARS || total > ai::AGENT_MAX_TOTAL_CHARS {
                return Err(EngineError::Io("the selected AI source exceeds its character limit".into()));
            }
            sources.push(ai::AgentFile { relative: relative.clone(), kind, text });
            receipts.push(receipt);
        }
        let content = ai::agent_preview(&prompt, &sources);
        let scope = self.make_ai_scope(receipts, None)?;
        self.ai_grant_preview(Action::Agent { prompt, files: files.to_vec() }, scope, ai::AGENT_SYSTEM, content, sources)
    }

    pub(crate) fn take_ai_grant(&mut self, params: &Value) -> Result<Grant> {
        let grant = self.ai_grant.take().ok_or_else(stale)?;
        if params.get("grant").and_then(Value::as_str) != Some(grant.token.as_str()) {
            return Err(stale());
        }
        Ok(grant)
    }

    pub(crate) fn send_granted_ai(&mut self, grant: Grant, action: Action) -> Result<()> {
        if action != grant.action {
            return Err(stale());
        }
        self.check_ai_scope(&grant.scope)?;
        let credential = self.send_credential(&grant.credential)?;
        // No second credential lookup, rebuilt payload, routing or retry.
        let request = grant.request.authorize(credential.as_deref()).map_err(|_| credential_unverified())?;
        self.check_ai_scope(&grant.scope)?;
        let (tx, rx) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        #[cfg(test)]
        let fake_answer = self.ai_fake.as_ref().map(|fake| {
            fake.sent.lock().unwrap().push(request.visible_for_test());
            fake.answer.clone()
        });
        #[cfg(not(test))]
        let fake_answer: Option<String> = None;
        if let Some(answer) = fake_answer {
            let _ = tx.send(Ok(answer));
        } else {
            let worker = cancel.clone();
            std::thread::Builder::new()
                .name("pho-typeset-ai".into())
                .spawn(move || {
                    let _ = tx.send(ai::request_prepared(request, &worker));
                })
                .map_err(|error| EngineError::Io(error.to_string()))?;
        }
        let job = AiJob { rx, cancel, scope: Arc::new(grant.scope) };
        match action {
            Action::Explain(_) => self.ai_job = Some(job),
            Action::Rewrite { .. } => self.rewrite_job = Some(job),
            Action::Agent { .. } => {
                self.agent_sources = grant.agent_sources;
                self.agent_job = Some(job);
            }
        }
        Ok(())
    }

    pub(crate) fn ai_job_in_scope(&self, job: &AiJob) -> bool {
        !job.cancel.load(Ordering::Relaxed) && self.ai_scope_matches(&job.scope)
    }

    pub(crate) fn accept_ai_reply(&self, job: &AiJob) -> Result<()> {
        self.check_ai_scope(&job.scope)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> (tempfile::TempDir, Session) {
        let tmp = tempfile::tempdir().unwrap();
        fs::write(tmp.path().join("main.tex"), "Hello original.\n").unwrap();
        fs::write(tmp.path().join("other.tex"), "Other source.\n").unwrap();
        let mut session = Session::new();
        session.open_project(tmp.path()).unwrap();
        session.ai_fake = Some(FakeTransport {
            env: Some(("ANTHROPIC_API_KEY", "synthetic-secret-A".into())),
            stored: Ok(None),
            sent: Arc::new(Mutex::new(Vec::new())),
            answer: "Synthetic reply".into(),
            keychain_reads: std::cell::Cell::new(0),
            capture_attempts: std::cell::Cell::new(0),
        });
        (tmp, session)
    }

    fn sent(s: &Session) -> Vec<Value> {
        s.ai_fake.as_ref().unwrap().sent.lock().unwrap().clone()
    }
    fn preview(s: &mut Session) -> Value {
        s.execute("editor.rewrite.preview", &json!({"start":0,"end":5,"action":"grammar"})).unwrap()
    }
    fn send(s: &mut Session, p: &Value) -> Result<Value> {
        s.execute("editor.rewrite.explain", &json!({"start":0,"end":5,"action":"grammar","grant":p["grant"]}))
    }
    fn agent(s: &mut Session, files: &[&str]) -> Value {
        s.execute("ai.agent.preview", &json!({"prompt":"Rewrite","files":files})).unwrap()
    }
    fn send_agent(s: &mut Session, p: &Value, files: &[&str]) -> Result<Value> {
        s.execute("ai.agent.run", &json!({"prompt":"Rewrite","files":files,"grant":p["grant"]}))
    }

    #[test]
    fn fp6_exact_frozen_wire_once_and_missing_or_wrong_or_replayed_grant() {
        let (tmp, mut s) = fixture();
        let p = preview(&mut s);
        assert_eq!(s.ai_fake.as_ref().unwrap().keychain_reads.get(), 0);
        assert!(!p.to_string().contains("synthetic-secret"));
        assert_eq!(p["wire"]["body"]["system"], ai::REWRITE_SYSTEM);
        assert_eq!(p["wire"]["body"]["messages"][0]["content"], p["content"]);
        assert_eq!(p["wire"]["body"]["fallbacks"], "default");
        assert!(p["preview"].as_str().unwrap().contains("server-side-fallback"));
        send(&mut s, &p).unwrap();
        assert_eq!(sent(&s), vec![p["wire"].clone()]);
        assert!(send(&mut s, &p).is_err());
        let p = preview(&mut s);
        assert!(s.execute("editor.rewrite.explain", &json!({"start":0,"end":5,"action":"grammar"})).is_err());
        assert!(send(&mut s, &p).is_err());
        let p = preview(&mut s);
        assert!(s.execute("editor.rewrite.explain", &json!({"start":0,"end":4,"action":"grammar","grant":p["grant"]})).is_err());
        assert!(send(&mut s, &p).is_err());
        let p = preview(&mut s);
        assert!(s.execute("editor.rewrite.explain", &json!({"start":0,"end":5,"action":"grammar","grant":123})).is_err());
        assert!(send(&mut s, &p).is_err());
        assert_eq!(sent(&s).len(), 1);
        assert_eq!(fs::read_to_string(tmp.path().join("main.tex")).unwrap(), "Hello original.\n");
        assert!(!s.active_document().unwrap().dirty);
    }

    #[test]
    fn fp6_tab_revision_config_and_diagnostic_aba_invalidate() {
        let (tmp, mut s) = fixture();
        let p = preview(&mut s);
        s.open_file(tmp.path().join("other.tex")).unwrap();
        s.set_active(0);
        assert!(send(&mut s, &p).is_err());
        let p = preview(&mut s);
        s.active_document_mut().unwrap().text = "changed".into();
        s.mark_dirty(0);
        s.active_document_mut().unwrap().text = "Hello original.\n".into();
        s.mark_dirty(0);
        assert!(send(&mut s, &p).is_err());
        let p = preview(&mut s);
        let original = s.ai.model.clone();
        s.configure_ai("anthropic", "another-model", "").unwrap();
        s.configure_ai("anthropic", &original, "").unwrap();
        assert!(send(&mut s, &p).is_err());
        let mut diagnostic = Diagnostic::error("first problem");
        diagnostic.file = Some("main.tex".into());
        diagnostic.line = Some(1);
        s.diagnostics = vec![diagnostic.clone()];
        let p = s.execute("diagnostic.ai.preview", &json!({"index":0})).unwrap();
        s.ai_diagnostic_epoch = s.ai_diagnostic_epoch.wrapping_add(1);
        s.diagnostics = vec![diagnostic];
        assert!(s.execute("diagnostic.ai.explain", &json!({"index":0,"grant":p["grant"]})).is_err());
        assert!(sent(&s).is_empty());
    }

    #[test]
    fn fp6_exact_agent_order_unopened_bytes_and_diagnostic_wire() {
        let (tmp, mut s) = fixture();
        let p = agent(&mut s, &["other.tex", "main.tex"]);
        assert_eq!(p["files"], json!(["other.tex", "main.tex"]));
        assert!(send_agent(&mut s, &p, &["main.tex", "other.tex"]).is_err());
        let p = agent(&mut s, &["other.tex"]);
        fs::write(tmp.path().join("other.tex"), "Changed external.\n").unwrap();
        assert!(send_agent(&mut s, &p, &["other.tex"]).is_err());
        assert!(sent(&s).is_empty());
        let p = agent(&mut s, &["other.tex"]);
        assert!(!p["content"].as_str().unwrap().contains("Hello original"));
        send_agent(&mut s, &p, &["other.tex"]).unwrap();
        assert_eq!(sent(&s), vec![p["wire"].clone()]);
        fs::write(tmp.path().join("other.tex"), "Changed again.\n").unwrap();
        assert!(s.execute("ai.agent.poll", &json!({})).unwrap()["error"].is_string());
        let mut diagnostic = Diagnostic::error("Undefined example");
        diagnostic.file = Some("main.tex".into());
        diagnostic.line = Some(1);
        s.diagnostics = vec![diagnostic];
        let p = s.execute("diagnostic.ai.preview", &json!({"index":0})).unwrap();
        assert_eq!(p["wire"]["body"]["system"], ai::EXPLANATION_SYSTEM);
        s.execute("diagnostic.ai.explain", &json!({"index":0,"grant":p["grant"]})).unwrap();
        assert_eq!(sent(&s)[1], p["wire"]);
        assert_eq!(s.execute("diagnostic.ai.poll", &json!({})).unwrap()["text"], "Synthetic reply");
    }

    #[test]
    fn fp6_env_and_keychain_changes_fail_without_transport_or_fallback() {
        let (_tmp, mut s) = fixture();
        let p = preview(&mut s);
        s.ai_fake.as_mut().unwrap().env = Some(("ANTHROPIC_API_KEY", "synthetic-secret-B".into()));
        assert!(send(&mut s, &p).is_err());
        s.ai_fake.as_mut().unwrap().env = None;
        s.ai_fake.as_mut().unwrap().stored = Ok(Some("stored-A".into()));
        let p = preview(&mut s);
        assert_eq!(s.ai_fake.as_ref().unwrap().keychain_reads.get(), 0);
        assert!(send(&mut s, &p).is_err());
        assert_eq!(s.ai_fake.as_ref().unwrap().keychain_reads.get(), 0);
        s.execute("ai.settings", &json!({})).unwrap();
        let before = s.ai_fake.as_ref().unwrap().keychain_reads.get();
        let p = preview(&mut s);
        assert_eq!(s.ai_fake.as_ref().unwrap().keychain_reads.get(), before);
        s.ai_fake.as_mut().unwrap().stored = Ok(Some("stored-B".into()));
        assert!(send(&mut s, &p).is_err());
        assert_eq!(s.ai_fake.as_ref().unwrap().keychain_reads.get(), before + 1);
        assert!(sent(&s).is_empty());
        s.execute("ai.settings", &json!({})).unwrap();
        let before = s.ai_fake.as_ref().unwrap().keychain_reads.get();
        let p = preview(&mut s);
        assert!(!p.to_string().contains("stored-B"));
        send(&mut s, &p).unwrap();
        assert_eq!(s.ai_fake.as_ref().unwrap().keychain_reads.get(), before + 1);
        assert_eq!(sent(&s), vec![p["wire"].clone()]);
    }

    #[test]
    fn fp6_endpoint_change_cancellation_and_late_result() {
        let (_tmp, mut s) = fixture();
        s.ai_fake.as_mut().unwrap().env = Some(("OPENAI_COMPATIBLE_API_KEY", "synthetic-local-key".into()));
        s.configure_ai("compatible", "model", "http://localhost:11434/v1/").unwrap();
        let p = preview(&mut s);
        assert_eq!(p["endpoint"], "http://localhost:11434/v1/chat/completions");
        s.configure_ai("compatible", "model", "https://example.invalid/v1").unwrap();
        assert!(send(&mut s, &p).is_err());
        let p = preview(&mut s);
        s.execute("editor.rewrite.cancel", &json!({})).unwrap();
        assert!(send(&mut s, &p).is_err());
        let p = preview(&mut s);
        send(&mut s, &p).unwrap();
        s.active_document_mut().unwrap().text = "new".into();
        s.mark_dirty(0);
        let late = s.execute("editor.rewrite.poll", &json!({})).unwrap();
        assert!(late.get("text").is_none() && late["error"].is_string());
    }

    #[test]
    fn fp6_invalid_endpoint_settings_do_not_create_an_expanded_request() {
        let (_tmp, mut s) = fixture();
        s.ai_fake.as_mut().unwrap().env = Some(("OPENAI_COMPATIBLE_API_KEY", "synthetic-key".into()));
        s.configure_ai("compatible", "model", "http://[::1]:11434/v1").unwrap();
        let p = preview(&mut s);
        assert_eq!(p["wire"]["endpoint"], "http://[::1]:11434/v1/chat/completions");
        for invalid in [
            "https://{one.invalid,two.invalid}/v1",
            "https://one.invalid/v[1-2]",
            "https://one.invalid/v1/../other",
            "https://one.invalid/v1/\rconfig",
        ] {
            assert!(s.configure_ai("compatible", "model", invalid).is_err());
            assert!(sent(&s).is_empty());
        }
        // Rejected settings never changed the actual config; the valid
        // reviewed descriptor remains the one exact fake request.
        send(&mut s, &p).unwrap();
        assert_eq!(sent(&s), vec![p["wire"].clone()]);
    }

    #[test]
    fn fp6_agent_rejects_disallowed_mixed_selection_before_any_capture() {
        let (tmp, mut s) = fixture();
        fs::write(tmp.path().join("references.bib"), "@book{private,title={Not selected}}").unwrap();
        fs::write(tmp.path().join("pho-typeset.toml"), "main = \"main.tex\"\n").unwrap();
        s.refresh_project().unwrap();
        let previous = agent(&mut s, &["main.tex"]);
        let before = s.ai_fake.as_ref().unwrap().capture_attempts.get();
        for files in [
            vec!["main.tex", "references.bib"],
            vec!["main.tex", "pho-typeset.toml"],
            vec!["references.bib", "main.tex"],
            vec!["main.tex", "main.tex"],
            vec!["main.tex", "../outside.tex"],
        ] {
            assert!(s.execute("ai.agent.preview", &json!({"prompt":"Check","files":files})).is_err());
            assert_eq!(s.ai_fake.as_ref().unwrap().capture_attempts.get(), before);
            assert!(s.ai_grant.is_none());
        }
        assert!(send_agent(&mut s, &previous, &["main.tex"]).is_err());
        assert!(sent(&s).is_empty());
    }

    #[test]
    fn fp6_refused_legacy_apply_preserves_preview_and_recovery_revokes_it() {
        let (tmp, mut s) = fixture();
        let p = preview(&mut s);
        assert!(s.execute("ai.agent.apply", &json!({"edits":[{"file":"other.tex","old":"not present","new":"x"}]})).is_err());
        // The checked A5 boundary now refuses raw edits before opening a tab
        // or retiring an unrelated live preview. Explicit Cancel still revokes.
        assert!(!s.documents.iter().any(|doc| doc.relative == "other.tex"));
        assert!(s.ai_grant.is_some());
        s.execute("editor.rewrite.cancel", &json!({})).unwrap();
        assert!(s.ai_grant.is_none());
        assert!(send(&mut s, &p).is_err());
        assert!(sent(&s).is_empty());
        let mut diagnostic = Diagnostic::error("Example");
        diagnostic.file = Some("main.tex".into());
        diagnostic.line = Some(1);
        s.diagnostics = vec![diagnostic];
        let p = s.execute("diagnostic.ai.preview", &json!({"index":0})).unwrap();
        s.execute("diagnostic.ai.cancel", &json!({})).unwrap();
        assert!(s.execute("diagnostic.ai.explain", &json!({"index":0,"grant":p["grant"]})).is_err());
        let p = s.execute("diagnostic.ai.preview", &json!({"index":0})).unwrap();
        s.execute("diagnostic.ai.explain", &json!({"index":0,"grant":p["grant"]})).unwrap();
        s.execute("diagnostic.ai.cancel", &json!({})).unwrap();
        assert!(s.execute("diagnostic.ai.poll", &json!({})).unwrap().get("text").is_none());
        let storage = tempfile::tempdir().unwrap();
        s.recovery = Some(recovery::Recovery::open(storage.path(), tmp.path()).unwrap());
        let p = preview(&mut s);
        assert!(s.ai_grant.is_some());
        let before_epoch = s.ai_scope_epoch;
        s.recovery.as_mut().unwrap().pending.push(recovery::Draft {
            path: "other.tex".into(),
            original: "Other source.\n".into(),
            text: "Recovered text.\n".into(),
            local_reference: false,
        });
        s.execute("recovery.restore", &json!({})).unwrap();
        assert_ne!(s.ai_scope_epoch, before_epoch);
        assert!(s.ai_grant.is_none());
        assert!(send(&mut s, &p).is_err());
        assert_eq!(sent(&s).len(), 1);
        assert_eq!(fs::read_to_string(tmp.path().join("other.tex")).unwrap(), "Other source.\n");
    }

    #[test]
    fn fp6_compatible_keyless_requires_verified_absence_and_still_absent_at_send() {
        let (_tmp, mut s) = fixture();
        s.ai_fake.as_mut().unwrap().env = None;
        s.ai_fake.as_mut().unwrap().stored = Err("keychain unavailable".into());
        s.configure_ai("compatible", "model", "http://localhost:11434/v1").unwrap();
        let reads = s.ai_fake.as_ref().unwrap().keychain_reads.get();
        let p = preview(&mut s);
        assert_eq!(p["credential"], "unverified");
        assert_eq!(reads, s.ai_fake.as_ref().unwrap().keychain_reads.get());
        assert!(send(&mut s, &p).is_err());
        assert_eq!(reads, s.ai_fake.as_ref().unwrap().keychain_reads.get());
        s.ai_fake.as_mut().unwrap().stored = Ok(None);
        s.ai_settings();
        let p = preview(&mut s);
        assert_eq!(p["credential"], "none");
        s.ai_fake.as_mut().unwrap().stored = Err("keychain became unavailable".into());
        assert!(send(&mut s, &p).is_err());
        s.ai_fake.as_mut().unwrap().stored = Ok(None);
        let p = preview(&mut s);
        s.ai_fake.as_mut().unwrap().stored = Ok(Some("synthetic-stored".into()));
        assert!(send(&mut s, &p).is_err());
        assert!(sent(&s).is_empty());
        s.ai_fake.as_mut().unwrap().stored = Ok(None);
        let p = preview(&mut s);
        send(&mut s, &p).unwrap();
        assert_eq!(sent(&s), vec![p["wire"].clone()]);
    }

    #[cfg(unix)]
    #[test]
    fn fp6_selected_replaced_link_and_same_bytes_replacement_rejected() {
        use std::os::unix::fs::symlink;
        let (tmp, mut s) = fixture();
        let path = tmp.path().join("other.tex");
        let p = agent(&mut s, &["other.tex"]);
        fs::rename(&path, tmp.path().join("previous.tex")).unwrap();
        fs::write(&path, "Other source.\n").unwrap();
        assert!(send_agent(&mut s, &p, &["other.tex"]).is_err());
        let p = agent(&mut s, &["other.tex"]);
        fs::rename(&path, tmp.path().join("second.tex")).unwrap();
        symlink(tmp.path().join("main.tex"), path).unwrap();
        assert!(send_agent(&mut s, &p, &["other.tex"]).is_err());
        assert!(sent(&s).is_empty());
        // The unrelated substituted path is not read or offered to the provider.
        let p = agent(&mut s, &["main.tex"]);
        assert!(!p["content"].as_str().unwrap().contains("Other source"));
    }
}
