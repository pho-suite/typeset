//! Dialogs hosted by craft-ui's `DialogHost`.
//!
//! Each dialog owns the state it edits and returns a result the app applies after the host run.
//! Static dialogs (about, shortcuts) only report Cancel. Dialogs that still borrow the session
//! directly remain on the egui modal host until their state is moved here.

use egui::Ui;
use pho_typeset_engine::table_boundary::{
    AssetEditStamp, AssetSelectionToken, CaptionEditStamp, FormulaEditStamp, TableCellTarget, TableEditOperation, TableEditStamp,
};
use pho_ui::contract::{Bind, Entry, ShowContainer as _};
use pho_ui::dialog::{Dialog, DialogId, DialogResult, StackDialog, dialog_id};

use crate::i18n::{t, tf};

use crate::{
    AiSettings, AiState, BibEditState, Confirmation, DiagnosticHelp, DoiPreview, FileAction, FileActionState, RewriteAction, RewriteSession, SYMBOLS,
    SpellIssue, TemplateKind,
};

pub(crate) const TEMPLATE: &str = "template";
pub(crate) const VISUAL_CAPTION: &str = "visual-caption";
pub(crate) const VISUAL_ASSET: &str = "visual-asset";
pub(crate) const VISUAL_FORMULA: &str = "visual-formula";

pub(crate) fn suggestion_diff(original: &str, replacement: &str) -> String {
    crate::diff::lines(original, replacement)
        .into_iter()
        .map(|line| match line.change {
            crate::diff::Change::Same => format!("  {}", line.text),
            crate::diff::Change::Added => format!("+ {}", line.text),
            crate::diff::Change::Removed => format!("- {}", line.text),
        })
        .collect::<Vec<_>>()
        .join("\n")
}
pub(crate) const NEW_PROJECT: &str = "new-project";
pub(crate) const MAIN_RESOLVER: &str = "main-resolver";
pub(crate) const MAIN_SELECTOR: &str = "main-selector";
pub(crate) const SYMBOL: &str = "symbol";
pub(crate) const ABOUT: &str = "about";
pub(crate) const SHORTCUTS_ID: &str = "shortcuts";
pub(crate) const CONFIRMATION: &str = "confirmation";
pub(crate) const CITE: &str = "cite";
pub(crate) const BIB_IMPORT: &str = "bib-import";
pub(crate) const LOCAL_REFERENCES: &str = "local-references";
pub(crate) const ZOTERO: &str = "zotero";
pub(crate) const DOI: &str = "doi";
pub(crate) const DISCOVER: &str = "discover";
pub(crate) const FILE_ACTION: &str = "file-action";
pub(crate) const BIB_EDIT: &str = "bib-edit";
pub(crate) const REWRITE: &str = "rewrite";
pub(crate) const AI_AGENT: &str = "ai-agent";
pub(crate) const SUGGEST_EDIT: &str = "suggest-edit";
pub(crate) const PDF_ANNOTATION: &str = "pdf-annotation";
pub(crate) const DIAGNOSTIC: &str = "diagnostic";
pub(crate) const SPELLING: &str = "spelling";
pub(crate) const SETTINGS: &str = "settings";
pub(crate) const WORD_COUNT: &str = "word-count";
pub(crate) const PROJECT_WORD_COUNT: &str = "project-word-count";
pub(crate) const SECTION_WORD_COUNT: &str = "section-word-count";
pub(crate) const RENAME_PROJECT: &str = "rename-project";
pub(crate) const SETUP: &str = "setup";

#[derive(Clone)]
pub(crate) struct ReferenceDialogRow {
    pub path: std::path::PathBuf,
    pub line: u32,
    pub column: u32,
    pub label: String,
    pub checked: Option<(u64, String)>,
    pub declaration: bool,
}

#[derive(Clone)]
pub(crate) enum AppDialog {
    #[cfg(target_os = "linux")]
    ProjectCopy {
        state: crate::project_copy::CopyDialog,
    },
    NewProject {
        state: crate::project_flow::NewProject,
    },
    MainResolver {
        root: std::path::PathBuf,
        candidates: Vec<std::path::PathBuf>,
        reset: bool,
    },
    MainSelector {
        root: std::path::PathBuf,
        candidates: Vec<std::path::PathBuf>,
        current: String,
        source: String,
        query: String,
        focus: bool,
    },
    FileComparison {
        ours: String,
        theirs: String,
        dirty: bool,
    },
    MergePreview {
        merged: String,
        conflict: bool,
        token: u64,
    },
    TableDesigner {
        state: crate::designers::TableDesigner,
        typst: bool,
    },
    EquationDesigner {
        state: crate::designers::EquationDesigner,
        preview: Option<Result<egui::TextureHandle, String>>,
        preview_enabled: bool,
        preview_held: bool,
        typst: bool,
    },
    FigureDesigner {
        state: crate::designers::FigureDesigner,
        root: std::path::PathBuf,
    },
    Preflight {
        issues: Vec<PreflightIssue>,
        ignored: Vec<String>,
        pdf: Option<crate::editor::PdfReport>,
        has_pdf: bool,
        pdf_validation: Option<crate::editor::PdfValidation>,
        pdf_busy: bool,
        pdf_progress: Option<String>,
        profile: String,
    },
    Git {
        available: bool,
        repository: bool,
        status: String,
        history: String,
        diff: String,
        staged: String,
        branch: String,
        branches: Vec<String>,
        choice: usize,
        remote_branches: Vec<String>,
        remote_choice: usize,
        remotes: Vec<(String, String)>,
        upstream: Option<(String, u32, u32)>,
        network_running: bool,
        forge_preview: serde_json::Value,
        forge_status: Option<serde_json::Value>,
        forge_error: Option<String>,
        forge_running: bool,
        dirty: bool,
        message: String,
        new_branch: String,
        focus: bool,
    },
    RenameCitation {
        from: String,
        to: String,
        focus: bool,
    },
    ReplaceInProject {
        query: String,
        replacement: String,
        regex: bool,
        focus: bool,
    },
    ReplaceMatches {
        query: String,
        replacement: String,
        regex: bool,
        token: u64,
        matches: Vec<ReplaceMatchRow>,
    },
    Headings {
        file: String,
        headings: Vec<HeadingRow>,
        selected: Option<usize>,
        title: String,
    },
    TableCells {
        stamp: TableEditStamp,
        undo_available: bool,
        file: String,
        cells: Vec<TableCellRow>,
        formats: Vec<TableFormatRow>,
        selected: Option<usize>,
        text: String,
        scope: Option<std::ops::Range<usize>>,
        focus_cell: bool,
        paste: String,
        paste_error: Option<String>,
    },
    VisualCaption {
        stamp: CaptionEditStamp,
        text: String,
        focus: bool,
        undo_available: bool,
    },
    VisualFormula {
        stamp: FormulaEditStamp,
        expression: String,
        draft_epoch: Option<u64>,
        focus: bool,
        undo_available: bool,
    },
    VisualAsset {
        stamp: AssetEditStamp,
        candidates: Vec<String>,
        filter: String,
        selected: Option<AssetSelectionToken>,
        focus: bool,
        undo_available: bool,
    },
    Snippets {
        list: Vec<crate::snippets_store::Snippet>,
        name: String,
        body: String,
        selected: Option<usize>,
        focus: bool,
        dirty: bool,
    },
    TemplatePreview {
        texture: egui::TextureHandle,
    },
    SemanticInfo {
        text: String,
    },
    References {
        locations: Vec<ReferenceDialogRow>,
        notes: Vec<String>,
        show_empty: bool,
    },
    McpServer {
        command: String,
        audit_path: Option<String>,
        audit_lines: Vec<String>,
    },
    Comments {
        scope: Option<crate::review_runtime::Scope>,
        list: Vec<crate::comments_store::Comment>,
        stale: Vec<bool>,
        selected: Option<usize>,
        text: String,
        reply: String,
        reply_to: Option<usize>,
        suggestion: String,
        anchor: Option<(String, usize, usize, String)>,
        focus: bool,
        dirty: bool,
        copy_only: bool,
    },
    VersionedComments {
        managed: crate::review_runtime::ManageState,
    },
    ReviewImport {
        page: Box<crate::review_import::Page>,
    },
    ReviewExport {
        page: Box<crate::review_export::Page>,
    },
    ReviewUpgrade {
        generation: u64,
        summary: pho_typeset_engine::review_exchange_store::UpgradeSummary,
    },
    ReviewChange {
        generation: u64,
        before: Box<crate::comments_store::Comment>,
        after: Box<crate::comments_store::Comment>,
        source: Option<(String, bool)>,
    },
    ReviewReconcileV2 {
        generation: u64,
        accepted: bool,
        record: Box<crate::comments_store::Comment>,
    },
    FeedbackCopy {
        text: String,
    },
    Template {
        focus: bool,
    },
    Symbol {
        focus: bool,
    },
    Confirmation {
        confirmation: Confirmation,
        title: String,
        message: String,
        save_label: Option<&'static str>,
        continue_label: &'static str,
        focus: bool,
    },
    Cite {
        query: String,
        rows: Vec<(String, String, String)>,
        focus: bool,
        target: pho_typeset_engine::CitationInsertTarget,
    },
    LocalReferences {
        view: crate::local_references::LocalReferenceView,
    },
    BibImport {
        items: Vec<DoiPreview>,
        error: Option<String>,
        focus: bool,
    },
    Zotero {
        items: Vec<DoiPreview>,
        error: Option<String>,
        /// The request is running; Connect is disabled until it finishes.
        busy: bool,
        focus: bool,
    },
    Doi {
        input: String,
        url: Option<String>,
        error: Option<String>,
        preview: Option<DoiPreview>,
        /// The Crossref request is running; Fetch is disabled until it finishes.
        busy: bool,
        focus: bool,
    },
    Discover {
        source: String,
        query: String,
        url: Option<String>,
        items: Vec<crate::DiscoveryItem>,
        error: Option<String>,
        busy: bool,
        focus: bool,
    },
    FileAction {
        state: FileActionState,
    },
    BibEdit {
        state: BibEditState,
    },
    Rewrite {
        session: RewriteSession,
        focus: bool,
    },
    AiAgent {
        session: crate::AgentSession,
        focus: bool,
    },
    PdfAnnotation {
        generation: u64,
        stale: bool,
        page: u32,
        rect: [f32; 4],
        text: String,
        focus: bool,
    },
    SuggestEdit {
        scope: Option<crate::review_runtime::Scope>,
        file: String,
        start: usize,
        end: usize,
        original: String,
        replacement: String,
        note: String,
        focus: bool,
    },
    Diagnostic {
        help: DiagnosticHelp,
        ai: AiState,
        focus: bool,
    },
    Spelling {
        issues: Vec<SpellIssue>,
        languages: Vec<String>,
        language: Option<String>,
        path: Option<String>,
        focus: bool,
    },
    Settings {
        prefs: Preferences,
        focus: bool,
    },
    WordCount {
        stats: WordCount,
    },
    ProjectWordCount {
        report: pho_typeset_engine::ProjectWordCount,
    },
    SectionWordCount {
        report: pho_typeset_engine::SectionSourceReport,
    },
    RenameProject {
        id: String,
        title: String,
        focus: bool,
    },
    Setup {
        state: crate::setup_view::SetupState,
    },
    About,
    Shortcuts,
}

/// The figures the Word count dialog shows, as Overleaf lists them, for the active file.
#[derive(Clone)]
pub(crate) struct WordCount {
    pub file: String,
    pub literal_latex: bool,
    pub literal_typst: bool,
    pub project_available: bool,
    pub words: u64,
    pub headers: u64,
    pub math_inline: u64,
    pub math_display: u64,
    pub characters: u64,
    pub characters_no_spaces: u64,
    pub lines: u64,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ConfirmChoice {
    Cancel,
    Save,
    Continue,
}

// A dialog may have a sizing/layout pass before its visible pass. Keep the
// opening-frame guard for the whole egui frame, not only the mutable focus
// flag. One transient non-secret preview view per dialog (no grant or
// persisted state). This is presentation identity, never send authority.
fn ai_preview_opening(ui: &egui::Ui, view: std::num::NonZeroU64, focus: bool) -> bool {
    let id = ui.make_persistent_id("ai-preview-first-frame");
    let tag = view.get();
    let frame = ui.ctx().cumulative_frame_nr();
    ui.ctx().data_mut(|data| {
        if focus || data.get_temp::<(u64, u64)>(id).is_none_or(|(previous, _)| previous != tag) {
            data.insert_temp(id, (tag, frame));
        }
        data.get_temp::<(u64, u64)>(id).is_some_and(|(_, first)| first == frame)
    })
}

fn ai_send_button(ui: &mut egui::Ui, view: std::num::NonZeroU64, opening: bool) -> bool {
    let ready = ai_send_ready(ui, opening);
    // Raw input to a retired preview must not activate its replacement. The
    // non-secret view ID is separate from the opaque grant echoed on click.
    let id = ui.make_persistent_id(("ai-send-view", view.get()));
    crate::components::primary_button_with_id(ui, t("Send request"), id, ready).clicked()
}

fn ai_send_ready(ui: &egui::Ui, opening: bool) -> bool {
    !opening
        && !ui.input(|input| {
            input
                .events
                .iter()
                .any(|event| matches!(event, egui::Event::Key { key: egui::Key::Enter | egui::Key::Space, pressed: true, repeat: true, .. }))
        })
}

impl AppDialog {
    fn key(&self) -> &'static str {
        match self {
            #[cfg(target_os = "linux")]
            AppDialog::ProjectCopy { .. } => "project-copy",
            AppDialog::NewProject { .. } => NEW_PROJECT,
            AppDialog::MainResolver { .. } => MAIN_RESOLVER,
            AppDialog::MainSelector { .. } => MAIN_SELECTOR,
            AppDialog::FileComparison { .. } => "file-comparison",
            AppDialog::MergePreview { .. } => "file-merge",
            AppDialog::TableDesigner { .. } => "table-designer",
            AppDialog::EquationDesigner { .. } => "equation-designer",
            AppDialog::FigureDesigner { .. } => "figure-designer",
            AppDialog::Preflight { .. } => "preflight",
            AppDialog::Git { .. } => "git",
            AppDialog::RenameCitation { .. } => "rename-citation",
            AppDialog::ReplaceInProject { .. } | AppDialog::ReplaceMatches { .. } => "replace-project",
            AppDialog::Headings { .. } => "headings",
            AppDialog::TableCells { .. } => "table-cells",
            AppDialog::VisualCaption { .. } => VISUAL_CAPTION,
            AppDialog::VisualAsset { .. } => VISUAL_ASSET,
            AppDialog::VisualFormula { .. } => VISUAL_FORMULA,
            AppDialog::Snippets { .. } => "snippets",
            AppDialog::Comments { .. } => "comments",
            AppDialog::VersionedComments { .. }
            | AppDialog::ReviewImport { .. }
            | AppDialog::ReviewExport { .. }
            | AppDialog::ReviewUpgrade { .. }
            | AppDialog::ReviewChange { .. }
            | AppDialog::ReviewReconcileV2 { .. } => "feedback-v2",
            AppDialog::FeedbackCopy { .. } => "feedback-copy",
            AppDialog::TemplatePreview { .. } => "template-preview",
            AppDialog::SemanticInfo { .. } => "semantic-info",
            AppDialog::References { .. } => "references",
            AppDialog::McpServer { .. } => "mcp-server",
            AppDialog::Template { .. } => TEMPLATE,
            AppDialog::Symbol { .. } => SYMBOL,
            AppDialog::Confirmation { .. } => CONFIRMATION,
            AppDialog::Cite { .. } => CITE,
            AppDialog::BibImport { .. } => BIB_IMPORT,
            AppDialog::LocalReferences { .. } => LOCAL_REFERENCES,
            AppDialog::Zotero { .. } => ZOTERO,
            AppDialog::Doi { .. } => DOI,
            AppDialog::Discover { .. } => DISCOVER,
            AppDialog::FileAction { .. } => FILE_ACTION,
            AppDialog::BibEdit { .. } => BIB_EDIT,
            AppDialog::Rewrite { .. } => REWRITE,
            AppDialog::AiAgent { .. } => AI_AGENT,
            AppDialog::SuggestEdit { .. } => SUGGEST_EDIT,
            AppDialog::PdfAnnotation { .. } => PDF_ANNOTATION,
            AppDialog::Diagnostic { .. } => DIAGNOSTIC,
            AppDialog::Spelling { .. } => SPELLING,
            AppDialog::Settings { .. } => SETTINGS,
            AppDialog::WordCount { .. } => WORD_COUNT,
            AppDialog::ProjectWordCount { .. } => PROJECT_WORD_COUNT,
            AppDialog::SectionWordCount { .. } => SECTION_WORD_COUNT,
            AppDialog::RenameProject { .. } => RENAME_PROJECT,
            AppDialog::Setup { .. } => SETUP,
            AppDialog::About => ABOUT,
            AppDialog::Shortcuts => SHORTCUTS_ID,
        }
    }

    fn title(&self) -> String {
        match self {
            #[cfg(target_os = "linux")]
            AppDialog::ProjectCopy { .. } => t("Make a copy…").to_owned(),
            AppDialog::NewProject { .. } => t("New project").to_owned(),
            AppDialog::MainResolver { .. } => t("Choose main document").to_owned(),
            AppDialog::MainSelector { .. } => t("Main document").to_owned(),
            AppDialog::FileComparison { .. } => t("Compare file with disk").to_owned(),
            AppDialog::MergePreview { .. } => t("Three-way merge").to_owned(),
            AppDialog::TableDesigner { .. } => t("Table designer").to_owned(),
            AppDialog::EquationDesigner { .. } => t("Equation designer").to_owned(),
            AppDialog::FigureDesigner { .. } => t("Figure designer").to_owned(),
            AppDialog::Preflight { .. } => t("Submission check").to_owned(),
            AppDialog::Git { .. } => t("Git version control").to_owned(),
            AppDialog::RenameCitation { .. } => t("Rename citation key").to_owned(),
            AppDialog::ReplaceInProject { .. } | AppDialog::ReplaceMatches { .. } => t("Replace in open files").to_owned(),
            AppDialog::Headings { .. } => t("Section headings").to_owned(),
            AppDialog::TableCells { .. } => t("Table cells").to_owned(),
            AppDialog::VisualCaption { .. } => t("Edit caption").to_owned(),
            AppDialog::VisualFormula { .. } => t("Edit equation").to_owned(),
            AppDialog::VisualAsset { .. } => t("Change image").to_owned(),
            AppDialog::Snippets { .. } => t("Snippets").to_owned(),
            AppDialog::Comments { copy_only: true, .. } => t("Comment copy (read only)").to_owned(),
            AppDialog::Comments { .. } => t("Comments").to_owned(),
            AppDialog::VersionedComments { .. } => t("Versioned local feedback").to_owned(),
            AppDialog::ReviewImport { page } => page.title().to_owned(),
            AppDialog::ReviewExport { page } => page.title().to_owned(),
            AppDialog::ReviewUpgrade { .. } => t("Upgrade local feedback?").to_owned(),
            AppDialog::ReviewChange { .. } => t("Confirm feedback change").to_owned(),
            AppDialog::ReviewReconcileV2 { .. } => t("Update review decision?").to_owned(),
            AppDialog::FeedbackCopy { .. } => t("Feedback draft (read only)").to_owned(),
            AppDialog::TemplatePreview { .. } => t("Template preview").to_owned(),
            AppDialog::SemanticInfo { .. } => t("Symbol info").to_owned(),
            AppDialog::References { .. } => t("References").to_owned(),
            AppDialog::McpServer { .. } => t("MCP server").to_owned(),
            AppDialog::Template { .. } => t("New from template").to_owned(),
            AppDialog::Symbol { .. } => t("Insert symbol").to_owned(),
            AppDialog::Confirmation { title, .. } => title.clone(),
            AppDialog::Cite { .. } => t("Insert citation").to_owned(),
            AppDialog::BibImport { .. } => t("Import bibliography").to_owned(),
            AppDialog::LocalReferences { .. } => t("Local reference library").to_owned(),
            AppDialog::Zotero { .. } => t("Import from Zotero").to_owned(),
            AppDialog::Doi { .. } => t("Import DOI").to_owned(),
            AppDialog::Discover { .. } => t("Search references").to_owned(),
            AppDialog::FileAction { state } => match state.action {
                FileAction::New => t("New file").to_owned(),
                FileAction::Rename => t("Rename file").to_owned(),
                FileAction::Delete => t("Delete file").to_owned(),
            },
            AppDialog::BibEdit { .. } => t("Edit bibliography entry").to_owned(),
            AppDialog::Rewrite { .. } => t("Rewrite selection").to_owned(),
            AppDialog::AiAgent { .. } => t("AI multi-file edit").to_owned(),
            AppDialog::SuggestEdit { .. } => t("Suggest edit").to_owned(),
            AppDialog::PdfAnnotation { .. } => t("PDF annotation").to_owned(),
            AppDialog::Diagnostic { .. } => t("Problem explanation").to_owned(),
            AppDialog::Spelling { .. } => t("Spelling").to_owned(),
            AppDialog::Settings { .. } => t("Settings").to_owned(),
            AppDialog::WordCount { .. } => t("Word count").to_owned(),
            AppDialog::ProjectWordCount { .. } => t("Project source count").to_owned(),
            AppDialog::SectionWordCount { .. } => t("Section source count").to_owned(),
            AppDialog::RenameProject { .. } => t("Rename project").to_owned(),
            AppDialog::Setup { .. } => t("Install compilers").to_owned(),
            AppDialog::About => t("About PHO Typeset").to_owned(),
            AppDialog::Shortcuts => t("Keyboard shortcuts").to_owned(),
        }
    }
}

/// One occurrence shown in the replace preview, with its checkbox.
#[derive(Clone)]
pub(crate) struct ReplaceMatchRow {
    pub id: u64,
    pub file: String,
    pub line: u32,
    pub text: String,
    pub replacement: String,
    pub selected: bool,
}

/// One section heading offered by the structured editor.
#[derive(Clone)]
pub(crate) struct HeadingRow {
    pub line: u32,
    pub level: u8,
    pub title: String,
    pub start: usize,
    pub end: usize,
}

/// One editable table cell with its exact source range.
#[derive(Clone)]
pub(crate) struct TableCellRow {
    pub table: usize,
    pub row: usize,
    pub column: usize,
    pub text: String,
    pub start: usize,
    pub end: usize,
}

impl TableCellRow {
    fn target(&self) -> TableCellTarget {
        TableCellTarget { table: self.table, row: self.row, column: self.column, start: self.start, end: self.end, original: self.text.clone() }
    }
}

/// One table's editable formatting, as the cell list reports it.
#[derive(Clone)]
pub(crate) struct TableFormatRow {
    pub table: usize,
    pub columns: usize,
    /// The simple spec's letters, or `None` when it needs the source.
    pub alignment: Option<String>,
    pub booktabs: bool,
    pub complex: bool,
}

/// Where a preflight finding came from; source findings may lack a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PreflightIssueOrigin {
    Source,
    Pdf,
    PublicationWarning,
}

/// One preflight row: what is wrong and where its source lives.
#[derive(Clone)]
pub(crate) struct PreflightIssue {
    pub origin: PreflightIssueOrigin,
    pub message: String,
    pub file: Option<std::path::PathBuf>,
    pub line: u32,
    /// The local grammar rule, when the issue came from one.
    pub rule: Option<String>,
    /// Char range of the line for an opt-in AI grammar check.
    pub line_range: Option<(usize, usize)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ConflictAction {
    TakeDisk,
    KeepMine,
    SaveCopy,
    Merge,
}

pub(crate) enum AppDialogResult {
    #[cfg(target_os = "linux")]
    ProjectCopy(crate::project_copy::CopyAction),
    NewProject(crate::project_flow::NewProject),
    NewProjectCancelled(crate::project_flow::NewProject),
    MainSelected(std::path::PathBuf, std::path::PathBuf),
    MainResetSelected(std::path::PathBuf, std::path::PathBuf),
    MainReset(std::path::PathBuf),
    Template(TemplateKind),
    Symbol(&'static str),
    Confirmation(ConfirmChoice),
    Cite {
        key: String,
        target: pho_typeset_engine::CitationInsertTarget,
    },
    BibImport(usize),
    LocalReference(crate::local_references::LocalReferenceAction),
    OpenReferenceSettings(Box<Preferences>),
    ZoteroFetch,
    Zotero(usize),
    DoiFetch(String),
    DoiAdd,
    DiscoverFetch(String, String),
    DiscoverAdd(usize),
    FileSubmit(FileActionState),
    BibSave(BibEditState),
    Rewrite(RewriteAction),
    AiAgent(AgentAction),
    AddSuggestion {
        scope: Option<crate::review_runtime::Scope>,
        file: String,
        start: usize,
        end: usize,
        original: String,
        replacement: String,
        note: String,
    },
    AddPdfAnnotation {
        generation: u64,
        page: u32,
        rect: [f32; 4],
        text: String,
    },
    AiKey(AiKeyAction),
    Diagnostic(DiagnosticAction),
    Spelling(SpellAction),
    Settings(Box<Preferences>),
    OpenProjectWordCount,
    OpenFileWordCount,
    OpenSectionWordCount,
    OpenFileWordCountFromSections,
    RenameProject(String, String),
    Conflict(String, ConflictAction),
    MergeApply(u64),
    TableSnippet(String),
    EquationSnippet(String),
    FigureSnippet(String, String),
    PreflightOpen(std::path::PathBuf, u32),
    PreflightRewrite(std::path::PathBuf, usize, usize),
    PreflightValidatePdf(String),
    PreflightCancelPdf,
    IgnoreGrammarRule(String),
    RestoreGrammarRule(String),
    GitInit,
    GitCommit(String),
    GitIgnoreArtifacts,
    GitSwitchBranch(String),
    GitCreateBranch(String),
    GitDeleteBranch(String),
    GitDeleteRemoteBranch(String, String),
    GitFetch,
    GitPush,
    GitCancelNetwork,
    GitForgeCheck,
    GitForgeCancel,
    OpenLocation(std::path::PathBuf, u32, u32, Option<(u64, String)>),
    RenameCitation(String, String),
    ReplaceProject(String, String, bool),
    ReplaceSelected {
        query: String,
        replacement: String,
        regex: bool,
        token: u64,
        selected: Vec<u64>,
    },
    RenameHeading {
        start: usize,
        end: usize,
        original: String,
        title: String,
    },
    TableEdit {
        stamp: TableEditStamp,
        target: TableCellTarget,
        operation: TableEditOperation,
        scope: Option<std::ops::Range<usize>>,
    },
    UndoTableEdit(TableEditStamp, Option<std::ops::Range<usize>>),
    VisualCaptionApply(CaptionEditStamp, String),
    UndoVisualCaption(CaptionEditStamp),
    VisualFormulaApply(FormulaEditStamp, String),
    UndoVisualFormula(FormulaEditStamp),
    VisualAssetSelect(AssetEditStamp, String, String),
    VisualAssetClear(AssetEditStamp, AssetSelectionToken, String),
    VisualAssetApply(AssetEditStamp, AssetSelectionToken),
    UndoVisualAsset(AssetEditStamp),
    Snippets(Vec<crate::snippets_store::Snippet>, Option<String>),
    Comments(Vec<crate::comments_store::Comment>, Option<crate::review_runtime::Scope>),
    CommentApplySuggestion(Vec<crate::comments_store::Comment>, usize, Option<crate::review_runtime::Scope>),
    CommentRejectSuggestion(Vec<crate::comments_store::Comment>, usize, Option<crate::review_runtime::Scope>),
    CommentJump(crate::comments_store::Comment, Vec<crate::comments_store::Comment>, Option<crate::review_runtime::Scope>),
    CommentExport(Vec<crate::comments_store::Comment>, Option<crate::review_runtime::Scope>),
    CommentImport(Vec<crate::comments_store::Comment>, Option<crate::review_runtime::Scope>),
    CommentUpgrade(Vec<crate::comments_store::Comment>, Option<crate::review_runtime::Scope>),
    VersionedCommentCommand(u64, crate::review_runtime::Command, Box<crate::review_runtime::DraftFields>),
    ReviewImportAction(u64, Box<crate::review_import::Action>),
    ReviewExportAction(u64, Box<crate::review_export::Action>),
    ReviewUpgradeConfirm(u64),
    ReviewChangeConfirm(u64),
    ReviewReconcileConfirm(u64),
    ReviewRuntimeCancel(u64),
    ReviewRuntimeCancelWithDraft(u64, String),
    PreviewTemplate(crate::TemplateKind),
    Setup(crate::setup_view::SetupAction),
}

pub(crate) enum AgentAction {
    Preview(crate::AgentSession),
    Send(crate::AgentSession),
    Back(crate::AgentSession),
    Cancel(Option<std::num::NonZeroU64>),
    Apply { session: crate::AgentSession, ids: Vec<usize> },
    Suggest(Vec<crate::AgentEditRow>, Option<crate::review_runtime::Scope>),
    Undo(crate::AgentSession),
}

#[derive(Clone, PartialEq, Eq)]
pub(crate) enum AiKeyAction {
    Remember(String),
    Forget(String),
}

#[derive(Clone, PartialEq, Eq)]
pub(crate) enum DiagnosticAction {
    Preview,
    Send(String),
    CancelAi,
    Apply,
}

#[derive(Clone, PartialEq, Eq)]
pub(crate) enum SpellAction {
    GoTo(usize),
    Apply(usize, String),
    Ignore(usize, String, bool),
    AddWord(String),
    Recheck,
    Language(Option<String>),
}

impl AppDialogResult {
    pub(crate) fn key(&self) -> &'static str {
        match self {
            #[cfg(target_os = "linux")]
            AppDialogResult::ProjectCopy(_) => "project-copy",
            AppDialogResult::NewProject(_) | AppDialogResult::NewProjectCancelled(_) => NEW_PROJECT,
            AppDialogResult::MainSelected(..) | AppDialogResult::MainResetSelected(..) => MAIN_RESOLVER,
            AppDialogResult::MainReset(..) => MAIN_SELECTOR,
            AppDialogResult::Template(_) => TEMPLATE,
            AppDialogResult::Symbol(_) => SYMBOL,
            AppDialogResult::Confirmation(_) => CONFIRMATION,
            AppDialogResult::Conflict(..) => "file-comparison",
            AppDialogResult::MergeApply(_) => "file-merge",
            AppDialogResult::TableSnippet(_) => "table-designer",
            AppDialogResult::EquationSnippet(_) => "equation-designer",
            AppDialogResult::FigureSnippet(..) => "figure-designer",
            AppDialogResult::PreflightOpen(..)
            | AppDialogResult::PreflightRewrite(..)
            | AppDialogResult::PreflightValidatePdf(_)
            | AppDialogResult::PreflightCancelPdf
            | AppDialogResult::IgnoreGrammarRule(_)
            | AppDialogResult::RestoreGrammarRule(_) => "preflight",
            AppDialogResult::GitInit
            | AppDialogResult::GitCommit(_)
            | AppDialogResult::GitIgnoreArtifacts
            | AppDialogResult::GitSwitchBranch(_)
            | AppDialogResult::GitCreateBranch(_)
            | AppDialogResult::GitDeleteBranch(_)
            | AppDialogResult::GitDeleteRemoteBranch(..)
            | AppDialogResult::GitFetch
            | AppDialogResult::GitPush
            | AppDialogResult::GitCancelNetwork
            | AppDialogResult::GitForgeCheck
            | AppDialogResult::GitForgeCancel => "git",
            AppDialogResult::OpenLocation(..) => "references",
            AppDialogResult::RenameCitation(..) => "rename-citation",
            AppDialogResult::ReplaceProject(..) | AppDialogResult::ReplaceSelected { .. } => "replace-project",
            AppDialogResult::RenameHeading { .. } => "headings",
            AppDialogResult::TableEdit { .. } | AppDialogResult::UndoTableEdit(..) => "table-cells",
            AppDialogResult::VisualCaptionApply(..) | AppDialogResult::UndoVisualCaption(..) => VISUAL_CAPTION,
            AppDialogResult::VisualFormulaApply(..) | AppDialogResult::UndoVisualFormula(..) => VISUAL_FORMULA,
            AppDialogResult::VisualAssetSelect(..)
            | AppDialogResult::VisualAssetClear(..)
            | AppDialogResult::VisualAssetApply(..)
            | AppDialogResult::UndoVisualAsset(..) => VISUAL_ASSET,
            AppDialogResult::Snippets(..) => "snippets",
            AppDialogResult::Comments(..) | AppDialogResult::CommentApplySuggestion(..) | AppDialogResult::CommentRejectSuggestion(..) => "comments",
            AppDialogResult::CommentJump(..)
            | AppDialogResult::CommentExport(..)
            | AppDialogResult::CommentImport(..)
            | AppDialogResult::CommentUpgrade(..) => "comments",
            AppDialogResult::VersionedCommentCommand(..)
            | AppDialogResult::ReviewImportAction(..)
            | AppDialogResult::ReviewExportAction(..)
            | AppDialogResult::ReviewUpgradeConfirm(_)
            | AppDialogResult::ReviewChangeConfirm(_)
            | AppDialogResult::ReviewReconcileConfirm(_)
            | AppDialogResult::ReviewRuntimeCancel(_)
            | AppDialogResult::ReviewRuntimeCancelWithDraft(..) => "feedback-v2",
            AppDialogResult::PreviewTemplate(_) => "template-preview",
            AppDialogResult::Cite { .. } => CITE,
            AppDialogResult::BibImport(_) => BIB_IMPORT,
            AppDialogResult::LocalReference(_) => LOCAL_REFERENCES,
            AppDialogResult::OpenReferenceSettings(_) => SETTINGS,
            AppDialogResult::ZoteroFetch | AppDialogResult::Zotero(_) => ZOTERO,
            AppDialogResult::DoiFetch(_) | AppDialogResult::DoiAdd => DOI,
            AppDialogResult::DiscoverFetch(..) | AppDialogResult::DiscoverAdd(_) => DISCOVER,
            AppDialogResult::FileSubmit(_) => FILE_ACTION,
            AppDialogResult::BibSave(_) => BIB_EDIT,
            AppDialogResult::Rewrite(_) => REWRITE,
            AppDialogResult::AiAgent(_) => AI_AGENT,
            AppDialogResult::AddSuggestion { .. } => SUGGEST_EDIT,
            AppDialogResult::AddPdfAnnotation { .. } => PDF_ANNOTATION,
            AppDialogResult::AiKey(_) => SETTINGS,
            AppDialogResult::Diagnostic(_) => DIAGNOSTIC,
            AppDialogResult::Spelling(_) => SPELLING,
            AppDialogResult::Settings(_) => SETTINGS,
            AppDialogResult::OpenProjectWordCount => WORD_COUNT,
            AppDialogResult::OpenFileWordCount => PROJECT_WORD_COUNT,
            AppDialogResult::OpenSectionWordCount => WORD_COUNT,
            AppDialogResult::OpenFileWordCountFromSections => SECTION_WORD_COUNT,
            AppDialogResult::RenameProject(..) => RENAME_PROJECT,
            AppDialogResult::Setup(_) => SETUP,
        }
    }
}

impl StackDialog for AppDialog {
    type Result = AppDialogResult;

    fn id(&self) -> DialogId {
        dialog_id(self.key())
    }

    fn key(&self) -> Option<&str> {
        Some(self.key())
    }

    fn show(&mut self, ui: &mut Ui, stack: &pho_ui::dialog::DialogStack) -> Option<DialogResult<Self::Result>> {
        let mut open = true;
        let mut cancelled = false;
        let mut result = None;
        let title = self.title();
        // A compact frame balances every dialog's title and close action with the title row; the
        // roomy frame left the header twice as padded above the title as below it.
        let dialog = Dialog::new(title).pad(pho_ui::contract::Pad::Control).opened(Bind::bound(&mut open));
        // Settings has a measured two-column natural width up to 806.625pt
        // in Vietnamese. The default 80% cap clips its controls and Save
        // at the 900pt workspace minimum. Give only this dialog up to 90% of
        // the viewport width; keep the existing height cap and natural fit.
        let dialog = if matches!(self, AppDialog::Settings { .. }) {
            use pho_ui::contract::overlay::{OverlayFit, ViewportShare};
            dialog.overlay(|overlay| overlay.fit(OverlayFit::ContentCapped(ViewportShare::new(0.9, 0.9))))
        } else {
            dialog
        };
        let mut measurement = 0;
        let shown = dialog.show(ui, |ui, _cx| {
            // The first frame a dialog shows, craft-ui lays its body out twice in one pass: a
            // measuring run off-screen for its size, then the real run. Run with the same widget
            // IDs, every widget of the body was used twice (egui's debug build drew a red "ID
            // clash" label on each), and the measuring run spent one-shot state such as a focus
            // request. The measuring run gets a copy under IDs of its own, and its clicks and
            // results are dropped.
            if pho_ui::runtime::measure::active(ui.ctx()) {
                let mut copy = self.clone();
                if matches!(
                    copy,
                    Self::WordCount { .. } | Self::ProjectWordCount { .. } | Self::SectionWordCount { .. } | Self::About | Self::VisualAsset { .. }
                ) || copy.key() == "project-copy"
                {
                    // Craft can sweep these bodies more than once at different widths
                    // in one pass. Give each measuring copy its own widget IDs;
                    // reset the ordinal each show so measurement IDs remain bounded.
                    measurement += 1;
                    ui.push_id(("measuring", measurement), |ui| copy.body(ui));
                } else {
                    ui.push_id("measuring", |ui| copy.body(ui));
                }
            } else {
                (result, cancelled) = self.body(ui);
            }
            // The craft-ui dialog measures its body tight to the last full-height control; this
            // keeps a bottom margin under the last button in every dialog.
            let _ = ui.allocate_space(egui::vec2(1.0, crate::theme::spacing::MD));
        });
        if let Some(result) = result {
            return Some(DialogResult::Ok(result));
        }
        // The native close action stays in the title row for its slot, focus and AccessKit; this
        // paints it with breathing room from the header rule and captures pointer clicks.
        let closed_by_button = !pho_ui::runtime::measure::active(ui.ctx())
            && shown.response.rect.width() > 0.0
            && crate::widgets::dialog_close_overlay(ui.ctx(), self.key(), shown.response.rect, stack.is_top(self.id()));
        if closed_by_button || cancelled || !open || shown.output.closed.is_some() {
            if matches!(self, AppDialog::VersionedComments { managed } if managed.has_unsaved_fields()) {
                // Keep the actual pinned modal/drafts alive until the explicit
                // Save/Discard/Copy controls resolve the authored fields.
                ui.ctx().request_repaint();
                None
            } else {
                Some(self.cancel_result())
            }
        } else {
            None
        }
    }
}

impl AppDialog {
    /// Result when the shell closes without an explicit action (Escape, title-bar close, click
    /// outside). Edits held in stateful dialogs are kept instead of silently discarded.
    fn cancel_result(&self) -> DialogResult<AppDialogResult> {
        match self {
            #[cfg(target_os = "linux")]
            AppDialog::ProjectCopy { .. } => DialogResult::Ok(AppDialogResult::ProjectCopy(crate::project_copy::CopyAction::Cancel)),
            AppDialog::NewProject { state } => DialogResult::Ok(AppDialogResult::NewProjectCancelled(state.clone())),
            AppDialog::Comments { list, scope, dirty: true, copy_only: false, .. } => {
                DialogResult::Ok(AppDialogResult::Comments(list.clone(), scope.clone()))
            }
            AppDialog::VersionedComments { managed } => DialogResult::Ok(if let Some(text) = managed.drafts().copy_text() {
                AppDialogResult::ReviewRuntimeCancelWithDraft(managed.generation, text)
            } else {
                AppDialogResult::ReviewRuntimeCancel(managed.generation)
            }),
            AppDialog::ReviewImport { page } => DialogResult::Ok(AppDialogResult::ReviewRuntimeCancel(page.generation())),
            AppDialog::ReviewExport { page } => DialogResult::Ok(AppDialogResult::ReviewRuntimeCancel(page.generation())),
            AppDialog::ReviewUpgrade { generation, .. }
            | AppDialog::ReviewChange { generation, .. }
            | AppDialog::ReviewReconcileV2 { generation, .. } => DialogResult::Ok(AppDialogResult::ReviewRuntimeCancel(*generation)),
            AppDialog::Snippets { list, dirty: true, .. } => DialogResult::Ok(AppDialogResult::Snippets(list.clone(), None)),
            _ => DialogResult::Cancel,
        }
    }
}

impl AppDialog {
    /// The dialog's content: the result it chose, and whether it asked to close.
    fn body(&mut self, ui: &mut Ui) -> (Option<AppDialogResult>, bool) {
        let mut cancelled = false;
        let mut result = None;
        match self {
            #[cfg(target_os = "linux")]
            AppDialog::ProjectCopy { state } => {
                result = state.show(ui).map(AppDialogResult::ProjectCopy);
            }
            AppDialog::Setup { state } => {
                let mut action = None;
                crate::setup_view::show(ui, state, &mut action, &mut cancelled);
                result = action.map(AppDialogResult::Setup);
            }
            AppDialog::NewProject { state } => {
                ui.set_max_width(crate::theme::size::PDF_PANE.min(ui.available_width()));
                ui.label(t("Project name"));
                crate::components::field(
                    ui,
                    t("Project name"),
                    &mut state.name,
                    crate::components::FieldOptions { focus: std::mem::take(&mut state.focus), ..Default::default() },
                );
                ui.label(t("Parent folder"));
                crate::components::field(
                    ui,
                    t("Parent folder"),
                    &mut state.location,
                    crate::components::FieldOptions { mono: true, ..Default::default() },
                );
                if crate::components::button(ui, t("Choose folder…"), crate::components::Kind::Secondary).clicked()
                    && let Some(folder) = rfd::FileDialog::new().pick_folder()
                {
                    state.location = folder.display().to_string();
                }
                let mut selected = TEMPLATES.iter().position(|template| *template == state.template).unwrap_or(0) as u32;
                let entries: Vec<_> =
                    TEMPLATES.iter().enumerate().map(|(index, template)| Entry::new(index as u32, crate::i18n::t(template.label()))).collect();
                ui.label(t("Template"));
                crate::components::select(ui, t("Template"), &mut selected, &entries);
                state.template = TEMPLATES[selected as usize];
                ui.label(egui::RichText::new(t("Template preview")).small().weak());
                let preview: String = state.template.content().lines().take(24).collect::<Vec<_>>().join("\n");
                egui::ScrollArea::vertical().max_height(crate::theme::size::TEMPLATE_PREVIEW).id_salt("template-preview").show(ui, |ui| {
                    // Read-only: picking the template is the only way it reaches a file.
                    ui.add(egui::Label::new(egui::RichText::new(preview).monospace().small()).wrap());
                });
                if !state.template.files().is_empty() {
                    let files: Vec<&str> =
                        std::iter::once(state.template.file()).chain(state.template.files().iter().map(|(path, _)| *path)).collect();
                    ui.label(egui::RichText::new(tf("Template files: {files}", &[("files", &files.join(", "))])).small().weak());
                }
                ui.label(egui::RichText::new(state.template.provenance()).small().weak());
                ui.label(t("A new subfolder will be created. Compilers can be installed later; no build runs automatically."));
                // Validation is read-only and shown as the user types; create waits for a valid target.
                let target = state.target();
                let inline_error = (!state.name.trim().is_empty()).then(|| target.as_ref().err()).flatten();
                if let Ok(target) = &target {
                    ui.label(target.display().to_string());
                }
                if let Some(error) = inline_error.or(state.error.as_ref()) {
                    let response = ui.label(egui::RichText::new(error).color(crate::theme::error(ui)));
                    ui.ctx().accesskit_node_builder(response.id, |node| node.set_live(egui::accesskit::Live::Polite));
                }
                if crate::components::button(ui, t("Render preview…"), crate::components::Kind::Secondary).clicked() {
                    result = Some(AppDialogResult::PreviewTemplate(state.template));
                }
                let (cancel, create) =
                    crate::components::dialog_footer(ui, t("Cancel"), t("Create"), crate::components::Confirm::Primary, target.is_ok());
                if cancel.clicked() {
                    cancelled = true;
                }
                if create.clicked() {
                    match state.target() {
                        Ok(_) => result = Some(AppDialogResult::NewProject(state.clone())),
                        Err(error) => state.error = Some(error),
                    }
                }
            }
            AppDialog::MainSelector { root, candidates, current, source, query, focus } => {
                ui.label(tf("Current main: {main}", &[("main", current)]));
                ui.label(tf("Selection source: {source}", &[("source", source)]));
                crate::components::field(
                    ui,
                    t("Search source files"),
                    query,
                    crate::components::FieldOptions {
                        search: true,
                        placeholder: Some(t("Filter by path…")),
                        focus: std::mem::take(focus),
                        ..Default::default()
                    },
                );
                let needle = query.trim().to_lowercase();
                // A book can list thousands of sources; the list scrolls and filters.
                egui::ScrollArea::vertical().max_height(crate::theme::size::SOURCE_LIST).id_salt("main-selector").show(ui, |ui| {
                    let mut shown = false;
                    for main in candidates.iter().filter(|main| needle.is_empty() || main.to_string_lossy().to_lowercase().contains(&needle)) {
                        shown = true;
                        if crate::components::button(ui, &main.display().to_string(), crate::components::Kind::Secondary).clicked() {
                            result = Some(AppDialogResult::MainSelected(root.clone(), main.clone()));
                        }
                    }
                    if !shown {
                        ui.label(t("No source files match your search."));
                    }
                });
                if crate::components::button(ui, t("Reset to project default"), crate::components::Kind::Secondary).clicked() {
                    result = Some(AppDialogResult::MainReset(root.clone()));
                }
                if crate::components::button(ui, t("Cancel"), crate::components::Kind::Secondary).clicked() {
                    cancelled = true;
                }
            }
            AppDialog::MainResolver { root, candidates, reset } => {
                ui.label(t(
                    "More than one source can be the main document. Choose one; existing unsaved work is kept until the switch is confirmed.",
                ));
                // A book can list many candidates; Cancel must stay reachable.
                egui::ScrollArea::vertical().max_height(crate::theme::size::SOURCE_LIST).id_salt("main-resolver").show(ui, |ui| {
                    for main in candidates.iter() {
                        if crate::components::button(ui, &main.display().to_string(), crate::components::Kind::Secondary).clicked() {
                            result = Some(if *reset {
                                AppDialogResult::MainResetSelected(root.clone(), main.clone())
                            } else {
                                AppDialogResult::MainSelected(root.clone(), main.clone())
                            });
                        }
                    }
                });
                if crate::components::button(ui, t("Cancel"), crate::components::Kind::Secondary).clicked() {
                    cancelled = true;
                }
            }
            AppDialog::Template { focus } => {
                let mut focus_template = std::mem::take(focus);
                ui.set_max_width(420.0);
                ui.label(egui::RichText::new(t("Templates are small and local; they do not download packages.")).small().weak());
                for template in TEMPLATES {
                    let button = crate::components::button(ui, crate::i18n::t(template.label()), crate::components::Kind::Secondary);
                    if focus_template {
                        button.response.request_focus();
                        focus_template = false;
                    }
                    if button.clicked() {
                        result = Some(AppDialogResult::Template(template));
                    }
                }
                if crate::components::button(ui, t("Cancel"), crate::components::Kind::Secondary).clicked() {
                    cancelled = true;
                }
            }
            AppDialog::Symbol { focus } => {
                let mut focus_symbol = std::mem::take(focus);
                ui.set_max_width(360.0);
                egui::Grid::new("symbol-grid").num_columns(4).spacing([8.0, 8.0]).show(ui, |ui| {
                    for (index, (glyph, command)) in SYMBOLS.iter().enumerate() {
                        let button = crate::components::button_with(
                            ui,
                            glyph,
                            crate::components::Kind::Ghost,
                            None,
                            crate::components::Density::Compact,
                            true,
                        );
                        if focus_symbol {
                            button.response.request_focus();
                            focus_symbol = false;
                        }
                        button.response.clone().on_hover_text(*command);
                        ui.ctx().accesskit_node_builder(button.response.id, |node| node.set_label(*command));
                        if button.clicked() {
                            result = Some(AppDialogResult::Symbol(command));
                        }
                        if (index + 1) % 4 == 0 {
                            ui.end_row();
                        }
                    }
                });
                if crate::components::button(ui, t("Cancel"), crate::components::Kind::Secondary).clicked() {
                    cancelled = true;
                }
            }
            AppDialog::Confirmation { confirmation, message, save_label, continue_label, focus, .. } => {
                ui.set_max_width(440.0);
                ui.label(message.as_str());
                ui.add_space(crate::theme::spacing::SM);
                // Which choice throws work away: Discard (leaving unsaved files), Discard drafts, or a
                // history restore that overwrites the project. That one is drawn as a danger action.
                let (save_danger, continue_danger) = match confirmation {
                    Confirmation::Release(_) | Confirmation::RestoreHistory(_) | Confirmation::GitDeleteRemoteBranch { .. } => (false, true),
                    Confirmation::RecoverDrafts => (true, false),
                    Confirmation::ReviewReconcile { .. }
                    | Confirmation::BuildDirty
                    | Confirmation::BuildTrust { .. }
                    | Confirmation::ExportStalePdf { .. }
                    | Confirmation::RenameCitation { .. }
                    | Confirmation::GitFetch
                    | Confirmation::GitPush
                    | Confirmation::PreviewTemplate(_)
                    | Confirmation::RetexConfinement { .. } => (false, false),
                };
                ui.horizontal(|ui| {
                    let cancel = crate::components::secondary_button(
                        ui,
                        if matches!(confirmation, Confirmation::RecoverDrafts) { t("Later") } else { t("Cancel") },
                    );
                    if *focus && cancel.enabled() {
                        cancel.request_focus();
                    }
                    if cancel.clicked() {
                        result = Some(AppDialogResult::Confirmation(ConfirmChoice::Cancel));
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let go = if continue_danger {
                            crate::components::danger_button(ui, continue_label)
                        } else {
                            crate::components::primary_button(ui, continue_label)
                        };
                        if go.clicked() {
                            result = Some(AppDialogResult::Confirmation(ConfirmChoice::Continue));
                        }
                        if let Some(label) = save_label {
                            let save = if save_danger {
                                crate::components::danger_button(ui, label)
                            } else {
                                crate::components::secondary_button(ui, label)
                            };
                            if save.clicked() {
                                result = Some(AppDialogResult::Confirmation(ConfirmChoice::Save));
                            }
                        }
                    });
                });
            }
            AppDialog::Cite { query, rows, focus, target } => {
                ui.set_max_width(420.0);
                crate::components::field(
                    ui,
                    t("Search citations"),
                    query,
                    crate::components::FieldOptions {
                        search: true,
                        placeholder: Some(t("Search by key, title or author")),
                        fill: true,
                        focus: std::mem::take(focus),
                        ..Default::default()
                    },
                );
                let needle = query.to_lowercase();
                let mut any = false;
                egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                    for (key, title, year) in rows.iter() {
                        if !needle.is_empty() && !key.to_lowercase().contains(&needle) && !title.to_lowercase().contains(&needle) {
                            continue;
                        }
                        any = true;
                        let label = if year.is_empty() { format!("{key} — {title}") } else { format!("{key} — {title} ({year})") };
                        if crate::widgets::row(ui, crate::widgets::Row::new(&label).icon(crate::icons::CITE)).response.clicked() {
                            result = Some(AppDialogResult::Cite { key: key.clone(), target: target.clone() });
                        }
                    }
                });
                if !any {
                    ui.label(egui::RichText::new(t("No matching bibliography entries.")).weak());
                }
                ui.label(egui::RichText::new(t("The citation is inserted at the editor cursor.")).small().weak());
            }
            AppDialog::LocalReferences { view } => {
                let (action, close) = crate::local_references::show(ui, view);
                result = action.map(AppDialogResult::LocalReference);
                cancelled = close;
            }
            AppDialog::BibImport { items, error, focus } => {
                ui.label(
                    egui::RichText::new(t("Imported entries are added one at a time. Review the generated BibTeX before adding.")).small().weak(),
                );
                if let Some(error) = error {
                    ui.colored_label(crate::theme::error(ui), error);
                }
                egui::ScrollArea::vertical().id_salt("bib-import-items").max_height(380.0).show(ui, |ui| {
                    for (index, item) in items.iter().enumerate() {
                        ui.horizontal(|ui| {
                            ui.label(crate::fonts::semibold(&item.title).strong());
                            let add = crate::components::button_with(
                                ui,
                                t("Add"),
                                crate::components::Kind::Secondary,
                                None,
                                crate::components::Density::Compact,
                                true,
                            );
                            if *focus {
                                add.request_focus();
                                *focus = false;
                            }
                            if add.clicked() {
                                result = Some(AppDialogResult::BibImport(index));
                            }
                        });
                        ui.label(egui::RichText::new(format!("{} · {}", item.key, item.doi)).small().weak());
                        crate::theme::divider(ui);
                    }
                });
                *focus = false;
            }
            AppDialog::Zotero { items, error, busy, focus } => {
                ui.label(
                    egui::RichText::new(t(
                        "Zotero must be running with its local API. The request stays on localhost; no account or cloud data is used.",
                    ))
                    .small()
                    .weak(),
                );
                if let Some(error) = error {
                    ui.colored_label(crate::theme::error(ui), error);
                }
                ui.horizontal(|ui| {
                    let connect = crate::components::button_with(
                        ui,
                        t("Connect"),
                        crate::components::Kind::Primary,
                        None,
                        crate::components::Density::Regular,
                        !*busy,
                    );
                    if *focus {
                        connect.request_focus();
                        *focus = false;
                    }
                    if connect.clicked() {
                        result = Some(AppDialogResult::ZoteroFetch);
                    }
                    if *busy {
                        ui.label(egui::RichText::new(t("Connecting to Zotero…")).small().weak());
                    }
                });
                if !items.is_empty() {
                    crate::theme::divider(ui);
                    egui::ScrollArea::vertical().id_salt("zotero-items").max_height(360.0).show(ui, |ui| {
                        for (index, item) in items.iter().enumerate() {
                            ui.horizontal(|ui| {
                                ui.label(crate::fonts::semibold(&item.title).strong());
                                if crate::components::button_with(
                                    ui,
                                    t("Add"),
                                    crate::components::Kind::Secondary,
                                    None,
                                    crate::components::Density::Compact,
                                    true,
                                )
                                .clicked()
                                {
                                    result = Some(AppDialogResult::Zotero(index));
                                }
                            });
                            ui.label(egui::RichText::new(format!("{} · {}", item.key, item.doi)).small().weak());
                            crate::theme::divider(ui);
                        }
                    });
                }
            }
            AppDialog::Doi { input, url, error, preview, busy, focus } => {
                ui.label(egui::RichText::new(t("Crossref is contacted only after Fetch metadata. No project file is sent.")).small().weak());
                ui.horizontal(|ui| {
                    ui.label(t("DOI"));
                    crate::components::field(
                        ui,
                        t("DOI"),
                        input,
                        crate::components::FieldOptions { width: Some(360.0), mono: true, focus: std::mem::take(focus), ..Default::default() },
                    );
                });
                if let Some(url) = url {
                    ui.label(egui::RichText::new(crate::i18n::tf("Will request {url}", &[("url", &url.to_string())])).small().weak());
                }
                if let Some(error) = error {
                    let response = ui.colored_label(crate::theme::error(ui), error);
                    ui.ctx().accesskit_node_builder(response.id, |node| node.set_live(egui::accesskit::Live::Polite));
                }
                if let Some(preview) = preview {
                    crate::theme::divider(ui);
                    ui.label(crate::fonts::semibold(&preview.title).strong());
                    ui.label(egui::RichText::new(format!("{} · {}", preview.key, preview.doi)).small().weak());
                    if let Some(existing) = &preview.duplicate_of {
                        ui.label(
                            egui::RichText::new(tf("This DOI is already in the bibliography as {key}.", &[("key", existing)]))
                                .small()
                                .color(crate::theme::warning(ui)),
                        );
                    }
                    egui::ScrollArea::vertical().id_salt("doi-preview").max_height(220.0).show(ui, |ui| {
                        ui.add(egui::Label::new(egui::RichText::new(&preview.entry).text_style(crate::fonts::code_small())).selectable(true).wrap());
                    });
                }
                ui.horizontal_wrapped(|ui| {
                    if crate::components::button_with(
                        ui,
                        t("Fetch metadata"),
                        crate::components::Kind::Primary,
                        None,
                        crate::components::Density::Regular,
                        !*busy && !input.trim().is_empty(),
                    )
                    .clicked()
                    {
                        result = Some(AppDialogResult::DoiFetch(input.clone()));
                    }
                    if *busy {
                        ui.label(egui::RichText::new(t("Contacting Crossref…")).small().weak());
                    }
                    if preview.is_some() && crate::components::button(ui, t("Add to bibliography"), crate::components::Kind::Primary).clicked() {
                        result = Some(AppDialogResult::DoiAdd);
                    }
                });
            }
            AppDialog::Discover { source, query, url, items, error, busy, focus } => {
                ui.set_max_width(640.0);
                ui.label(
                    egui::RichText::new(t(
                        "Searches OpenAlex, DBLP or arXiv only after Search. Only the source and query are sent; no project file is sent.",
                    ))
                    .small()
                    .weak(),
                );
                ui.horizontal(|ui| {
                    ui.label(t("Source"));
                    let entries = [
                        Entry::new("openalex".to_string(), t("OpenAlex").to_owned()),
                        Entry::new("dblp".to_string(), t("DBLP").to_owned()),
                        Entry::new("arxiv".to_string(), t("arXiv").to_owned()),
                    ];
                    crate::components::select(ui, t("Source"), source, &entries);
                });
                ui.label(t("Search query"));
                crate::components::field(
                    ui,
                    t("Search query"),
                    query,
                    crate::components::FieldOptions {
                        width: Some(480.0),
                        mono: true,
                        focus: std::mem::take(focus),
                        placeholder: Some(t("Title, author, DOI or arXiv ID")),
                        ..Default::default()
                    },
                );
                if let Some(url) = url {
                    ui.label(egui::RichText::new(crate::i18n::tf("Will request {url}", &[("url", &url.to_string())])).small().weak());
                }
                if let Some(error) = error {
                    let response = ui.colored_label(crate::theme::error(ui), error);
                    ui.ctx().accesskit_node_builder(response.id, |node| node.set_live(egui::accesskit::Live::Polite));
                }
                if !items.is_empty() {
                    crate::theme::divider(ui);
                    egui::ScrollArea::vertical().id_salt("discover-items").max_height(360.0).show(ui, |ui| {
                        for (index, item) in items.iter().enumerate() {
                            ui.horizontal(|ui| {
                                ui.label(crate::fonts::semibold(&item.title).strong());
                                if crate::components::button_with(
                                    ui,
                                    t("Add"),
                                    crate::components::Kind::Secondary,
                                    None,
                                    crate::components::Density::Compact,
                                    !*busy,
                                )
                                .clicked()
                                {
                                    result = Some(AppDialogResult::DiscoverAdd(index));
                                }
                            });
                            let meta = [item.authors.as_str(), item.year.as_str(), item.venue.as_str()]
                                .into_iter()
                                .filter(|part| !part.is_empty())
                                .collect::<Vec<_>>()
                                .join(" · ");
                            if !meta.is_empty() {
                                ui.label(egui::RichText::new(meta).small().weak());
                            }
                            let ids = [item.key.as_str(), item.source.as_str(), item.doi.as_str()]
                                .into_iter()
                                .filter(|part| !part.is_empty())
                                .collect::<Vec<_>>()
                                .join(" · ");
                            ui.label(egui::RichText::new(ids).small().weak());
                            if let Some(existing) = &item.duplicate_of {
                                ui.label(
                                    egui::RichText::new(tf("This DOI is already in the bibliography as {key}.", &[("key", existing)]))
                                        .small()
                                        .color(crate::theme::warning(ui)),
                                );
                            }
                            crate::theme::divider(ui);
                        }
                    });
                }
                ui.horizontal_wrapped(|ui| {
                    let search = crate::components::button_with(
                        ui,
                        t("Search"),
                        crate::components::Kind::Primary,
                        None,
                        crate::components::Density::Regular,
                        !*busy && !query.trim().is_empty(),
                    );
                    if *focus {
                        search.request_focus();
                        *focus = false;
                    }
                    if search.clicked() {
                        result = Some(AppDialogResult::DiscoverFetch(source.clone(), query.clone()));
                    }
                    if *busy {
                        ui.label(egui::RichText::new(t("Searching references…")).small().weak());
                    }
                });
                *focus = false;
            }
            AppDialog::FileAction { state } => {
                ui.set_max_width(440.0);
                if state.action == FileAction::Delete {
                    ui.label(crate::i18n::tf("Delete {path}? This cannot be undone.", &[("path", &state.path.to_string())]));
                } else {
                    ui.label(t("Path"));
                    crate::components::field(
                        ui,
                        t("Path"),
                        &mut state.path,
                        crate::components::FieldOptions {
                            width: Some(360.0),
                            mono: true,
                            focus: std::mem::take(&mut state.focus),
                            ..Default::default()
                        },
                    );
                    ui.label(egui::RichText::new(t("Use a path inside the project, for example sections/new.tex.")).small().weak());
                }
                if let Some(error) = &state.error {
                    ui.label(egui::RichText::new(error.as_str()).color(crate::theme::error(ui)));
                }
                let (submit, emphasis) = match state.action {
                    FileAction::New => (t("Create"), crate::components::Confirm::Primary),
                    FileAction::Rename => (t("Rename"), crate::components::Confirm::Primary),
                    FileAction::Delete => (t("Delete"), crate::components::Confirm::Danger),
                };
                let (cancel, confirm) = crate::components::dialog_footer(ui, t("Cancel"), submit, emphasis, true);
                if cancel.clicked() {
                    cancelled = true;
                }
                if confirm.clicked() {
                    result = Some(AppDialogResult::FileSubmit(state.clone()));
                }
            }
            AppDialog::BibEdit { state } => {
                ui.label(egui::RichText::new(format!("{} · {}", state.key, state.entry_type)).monospace().weak());
                let mut focus_field = std::mem::take(&mut state.focus);
                for (label, value) in
                    [("Title", &mut state.title), ("Author", &mut state.author), ("Year", &mut state.year), ("Venue", &mut state.venue)]
                {
                    let label = crate::i18n::t(label);
                    ui.horizontal(|ui| {
                        ui.label(label);
                        crate::components::field(
                            ui,
                            label,
                            value,
                            crate::components::FieldOptions { width: Some(360.0), focus: std::mem::take(&mut focus_field), ..Default::default() },
                        );
                    });
                }
                if let Some(error) = &state.error {
                    ui.colored_label(crate::theme::error(ui), error);
                }
                let (cancel, save) = crate::components::dialog_footer(ui, t("Cancel"), t("Save"), crate::components::Confirm::Primary, true);
                if cancel.clicked() {
                    cancelled = true;
                }
                if save.clicked() {
                    result = Some(AppDialogResult::BibSave(state.clone()));
                }
            }
            AppDialog::AiAgent { session, focus } => {
                ui.set_max_width(620.0);
                if matches!(session.stage, crate::AgentStage::Compose) {
                    ui.label(
                        egui::RichText::new(t("Sends only the files checked below and your instruction to the provider you chose. The model returns proposed edits; nothing is applied, saved or built until you review and approve each change. The authentication key, if used, comes from the environment or system keychain and goes in the provider authentication header, not the preview."))
                            .small()
                            .weak(),
                    );
                    ui.label(crate::fonts::semibold(t("Files to send")).strong());
                    egui::ScrollArea::vertical().id_salt("ai-agent-files").max_height(150.0).show(ui, |ui| {
                        if session.files.is_empty() {
                            ui.label(t("No LaTeX or Typst source files found in this project."));
                        }
                        for file in &mut session.files {
                            crate::components::checkbox(ui, &file.relative, &mut file.selected);
                        }
                    });
                    ui.label(crate::fonts::semibold(t("Instruction")).strong());
                    crate::components::multiline_field(
                        ui,
                        t("Instruction"),
                        &mut session.prompt,
                        t("Describe the change you want across these files"),
                        4,
                    );
                    let ready = !session.prompt.trim().is_empty() && session.files.iter().any(|file| file.selected);
                    let (cancel, preview) =
                        crate::components::dialog_footer(ui, t("Cancel"), t("Preview request"), crate::components::Confirm::Primary, ready);
                    if *focus {
                        preview.request_focus();
                        *focus = false;
                    }
                    if cancel.clicked() {
                        cancelled = true;
                    }
                    if preview.clicked() && ready {
                        result = Some(AppDialogResult::AiAgent(AgentAction::Preview(session.clone())));
                    }
                } else if let crate::AgentStage::Preview { content, provider, model, credential, send_view, .. } = &session.stage {
                    ui.label(
                        egui::RichText::new(t("Sends only the checked files and your instruction to the provider you chose. Nothing is applied, saved or built until you approve the proposed changes."))
                            .small()
                            .weak(),
                    );
                    ui.label(crate::i18n::tf(
                        "Sends to {provider} ({model}). This exact request will be sent:",
                        &[("provider", &provider.to_string()), ("model", &model.to_string())],
                    ));
                    ui.label(crate::ai_flow::credential_label(credential));
                    let opening = ai_preview_opening(ui, *send_view, *focus);
                    egui::ScrollArea::vertical().id_salt("ai-agent-request").max_height(220.0).show(ui, |ui| {
                        let preview = ui.add(
                            egui::Label::new(egui::RichText::new(content.as_str()).text_style(crate::fonts::code_small())).selectable(true).wrap(),
                        );
                        if opening {
                            preview.request_focus();
                        }
                    });
                    *focus = false;
                    ui.horizontal_wrapped(|ui| {
                        if ai_send_button(ui, *send_view, opening) {
                            result = Some(AppDialogResult::AiAgent(AgentAction::Send(session.clone())));
                        }
                        if crate::components::button(ui, t("Back"), crate::components::Kind::Ghost).clicked() {
                            result = Some(AppDialogResult::AiAgent(AgentAction::Back(session.clone())));
                        }
                        if crate::components::button(ui, t("Cancel AI request"), crate::components::Kind::Ghost).clicked() {
                            result = Some(AppDialogResult::AiAgent(AgentAction::Cancel(session.chat_turn)));
                        }
                    });
                } else if matches!(session.stage, crate::AgentStage::Running) {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(t("Waiting for the provider…"));
                        let cancel = crate::components::button(ui, t("Cancel AI request"), crate::components::Kind::Ghost);
                        if *focus {
                            cancel.request_focus();
                            *focus = false;
                        }
                        if cancel.clicked() {
                            result = Some(AppDialogResult::AiAgent(AgentAction::Cancel(session.chat_turn)));
                        }
                    });
                } else if matches!(session.stage, crate::AgentStage::Result { .. }) {
                    let mut chosen = Vec::new();
                    let mut apply_clicked = false;
                    let mut suggest_clicked = false;
                    if let crate::AgentStage::Result { summary, edits, error, proposal, result_view, apply_view } = &mut session.stage {
                        let opening = ai_preview_opening(ui, *apply_view, *focus);
                        if !summary.is_empty() {
                            let label = ui.add(egui::Label::new(egui::RichText::new(summary.as_str()).small().weak()).selectable(true));
                            if opening && *focus {
                                label.request_focus();
                            }
                        }
                        if let Some(error) = error {
                            ui.label(egui::RichText::new(error.as_str()).color(crate::theme::error(ui)));
                        }
                        if edits.is_empty() {
                            ui.label(t("The AI proposed no changes for these files."));
                            let close = crate::components::button(ui, t("Close"), crate::components::Kind::Primary);
                            if *focus {
                                close.request_focus();
                                *focus = false;
                            }
                            if close.clicked() {
                                cancelled = true;
                            }
                        } else {
                            ui.label(
                                egui::RichText::new(t(
                                    "Review each proposed change. Only checked changes are applied, as unsaved edits you can Undo.",
                                ))
                                .small()
                                .weak(),
                            );
                            let before: Vec<_> = edits.iter().filter(|edit| edit.selected).map(|edit| edit.id).collect();
                            egui::ScrollArea::vertical().id_salt(("ai-agent-edits", result_view.get())).max_height(300.0).show(ui, |ui| {
                                for edit in edits.iter_mut() {
                                    let label = if edit.reason.is_empty() { edit.file.clone() } else { format!("{} — {}", edit.file, edit.reason) };
                                    ui.push_id(("agent-result-row", result_view.get(), edit.id), |ui| {
                                        crate::components::checkbox(ui, &label, &mut edit.selected);
                                    });
                                    egui::ScrollArea::vertical().id_salt(("ai-agent-diff", result_view.get(), edit.id)).max_height(140.0).show(
                                        ui,
                                        |ui| {
                                            ui.add(
                                                egui::Label::new(egui::RichText::new(edit.diff.as_str()).text_style(crate::fonts::code_small()))
                                                    .selectable(true)
                                                    .wrap(),
                                            );
                                        },
                                    );
                                }
                            });
                            chosen = edits.iter().filter(|edit| edit.selected).cloned().collect();
                            let changed = !chosen.iter().map(|edit| edit.id).eq(before);
                            if changed {
                                if let Some(view) = crate::ai_flow::new_preview_view() {
                                    *apply_view = view;
                                    ai_preview_opening(ui, *apply_view, true);
                                } else {
                                    *proposal = None;
                                    *error = Some(t("The AI proposal changed or is unavailable. Preview it again.").to_owned());
                                }
                            }
                            let ready = proposal.is_some() && !chosen.is_empty() && !changed && ai_send_ready(ui, opening);
                            let (cancel, apply) = ui
                                .horizontal(|ui| {
                                    let cancel = crate::components::secondary_button(ui, t("Cancel"));
                                    let apply = ui
                                        .with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            let id = ui.make_persistent_id(("agent-apply-view", apply_view.get()));
                                            crate::components::primary_button_with_id(ui, t("Apply selected changes"), id, ready)
                                        })
                                        .inner;
                                    (cancel, apply)
                                })
                                .inner;
                            if *focus && summary.is_empty() {
                                cancel.request_focus();
                            }
                            if cancel.clicked() {
                                cancelled = true;
                            }
                            apply_clicked = apply.clicked() && ready;
                            if !chosen.is_empty()
                                && crate::components::button(ui, t("Add selected as suggestions"), crate::components::Kind::Secondary).clicked()
                            {
                                suggest_clicked = true;
                            }
                        }
                    }
                    if apply_clicked {
                        result = Some(AppDialogResult::AiAgent(AgentAction::Apply {
                            session: session.clone(),
                            ids: chosen.iter().map(|edit| edit.id).collect(),
                        }));
                    } else if suggest_clicked {
                        result = Some(AppDialogResult::AiAgent(AgentAction::Suggest(chosen, session.feedback_scope.clone())));
                    }
                } else if let crate::AgentStage::Error(error) = &session.stage {
                    ui.label(egui::RichText::new(error.as_str()).color(crate::theme::error(ui)));
                    ui.horizontal_wrapped(|ui| {
                        let back = crate::components::button(ui, t("Back"), crate::components::Kind::Ghost);
                        if *focus {
                            back.request_focus();
                            *focus = false;
                        }
                        if back.clicked() {
                            result = Some(AppDialogResult::AiAgent(AgentAction::Back(session.clone())));
                        }
                        if crate::components::button(ui, t("Cancel AI request"), crate::components::Kind::Ghost).clicked() {
                            result = Some(AppDialogResult::AiAgent(AgentAction::Cancel(session.chat_turn)));
                        }
                    });
                } else if let crate::AgentStage::Applied { files, count, undo, undo_view } = &session.stage {
                    ui.label(crate::i18n::tf(
                        "Applied {count} change(s) in {files} to the editor buffers. Nothing is saved until you save.",
                        &[("count", &count.to_string()), ("files", &files.join(", "))],
                    ));
                    ui.label(t("AI preview changes are paused until explicit Save or project reopen. Review anchors against the changed source."));
                    let opening = ai_preview_opening(ui, *undo_view, *focus);
                    ui.horizontal_wrapped(|ui| {
                        let id = ui.make_persistent_id(("agent-undo-view", undo_view.get()));
                        let ready = !undo.is_empty() && ai_send_ready(ui, opening);
                        let undo_button = crate::components::secondary_button_with_id(ui, t("Undo changes"), id, ready);
                        if undo_button.clicked() && ready {
                            result = Some(AppDialogResult::AiAgent(AgentAction::Undo(session.clone())));
                        }
                        let close = crate::components::button(ui, t("Close"), crate::components::Kind::Primary);
                        if *focus {
                            close.request_focus();
                        }
                        if close.clicked() {
                            cancelled = true;
                        }
                    });
                }
                *focus = false;
            }
            AppDialog::Rewrite { session, focus } => {
                ui.set_max_width(520.0);
                ui.label(crate::fonts::semibold(if session.action == "grammar" { t("Fix grammar") } else { t("Make concise") }).strong());
                ui.label(
                    egui::RichText::new(
                        t("Sends only the selected passage to the provider you chose, which returns text for you to review. No full project files, log or settings. The authentication key, if used, comes from the environment or system keychain and goes in the provider authentication header, not the preview. Nothing is applied until you choose Apply."),
                    )
                    .small()
                    .weak(),
                );
                match &session.stage {
                    crate::RewriteStage::Preview(content) => {
                        ui.label(crate::i18n::tf(
                            "Sends to {provider} ({model}). This exact request will be sent:",
                            &[("provider", &session.provider.to_string()), ("model", &session.model.to_string())],
                        ));
                        ui.label(crate::ai_flow::credential_label(&session.credential));
                        let opening = ai_preview_opening(ui, session.send_view, *focus);
                        egui::ScrollArea::vertical().id_salt("rewrite-request").max_height(170.0).show(ui, |ui| {
                            let preview = ui.add(
                                egui::Label::new(egui::RichText::new(content.as_str()).text_style(crate::fonts::code_small()))
                                    .selectable(true)
                                    .wrap(),
                            );
                            if opening {
                                preview.request_focus();
                            }
                        });
                        *focus = false;
                        ui.horizontal_wrapped(|ui| {
                            if ai_send_button(ui, session.send_view, opening) {
                                result = Some(AppDialogResult::Rewrite(RewriteAction::Send(session.grant.clone())));
                            }
                            if crate::components::button(ui, t("Cancel AI rewrite"), crate::components::Kind::Ghost).clicked() {
                                result = Some(AppDialogResult::Rewrite(RewriteAction::Cancel));
                            }
                        });
                    }
                    crate::RewriteStage::Running => {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(t("Waiting for the provider…"));
                            let cancel = crate::components::button(ui, t("Cancel AI rewrite"), crate::components::Kind::Ghost);
                            if *focus {
                                cancel.request_focus();
                                *focus = false;
                            }
                            if cancel.clicked() {
                                result = Some(AppDialogResult::Rewrite(RewriteAction::Cancel));
                            }
                        });
                    }
                    crate::RewriteStage::Result { text, violations } => {
                        crate::theme::divider(ui);
                        ui.label(crate::fonts::semibold(t("Before")).strong());
                        egui::ScrollArea::vertical().id_salt("rewrite-before").max_height(120.0).show(ui, |ui| {
                            ui.add(
                                egui::Label::new(egui::RichText::new(&session.original).text_style(crate::fonts::code_small()))
                                    .selectable(true)
                                    .wrap(),
                            );
                        });
                        ui.label(crate::fonts::semibold(t("After (unverified)")).strong());
                        egui::ScrollArea::vertical().id_salt("rewrite-after").max_height(120.0).show(ui, |ui| {
                            ui.add(
                                egui::Label::new(egui::RichText::new(text.as_str()).text_style(crate::fonts::code_small())).selectable(true).wrap(),
                            );
                        });
                        if violations.is_empty() {
                            ui.horizontal_wrapped(|ui| {
                                let apply = crate::components::button(ui, t("Apply rewrite"), crate::components::Kind::Primary);
                                if *focus {
                                    apply.request_focus();
                                    *focus = false;
                                }
                                if apply.clicked() {
                                    result = Some(AppDialogResult::Rewrite(RewriteAction::Apply));
                                }
                                if crate::components::button(ui, t("Add as suggestion"), crate::components::Kind::Secondary).clicked() {
                                    result = Some(AppDialogResult::Rewrite(RewriteAction::Suggest));
                                }
                            });
                        } else {
                            let warning = ui
                                .label(egui::RichText::new(t("Not applied: the rewrite changed protected content.")).color(crate::theme::error(ui)));
                            ui.ctx().accesskit_node_builder(warning.id, |node| node.set_live(egui::accesskit::Live::Polite));
                            for violation in violations {
                                ui.label(egui::RichText::new(format!("• {violation}")).small());
                            }
                        }
                    }
                    crate::RewriteStage::Error(error) => {
                        ui.label(egui::RichText::new(error.as_str()).color(crate::theme::error(ui)));
                        let back = crate::components::button(ui, t("Back"), crate::components::Kind::Ghost);
                        if *focus {
                            back.request_focus();
                            *focus = false;
                        }
                        if back.clicked() {
                            result = Some(AppDialogResult::Rewrite(RewriteAction::Cancel));
                        }
                    }
                }
                *focus = false;
            }
            AppDialog::PdfAnnotation { generation, stale, page, rect, text, focus } => {
                ui.set_max_width(460.0);
                ui.label(crate::i18n::tf("Page {page}", &[("page", &page.to_string())]));
                ui.label(egui::RichText::new(t("Write a note for this region on the PDF.")).small().weak());
                ui.label(crate::fonts::semibold(t("Note")).strong());
                crate::components::multiline_field(ui, t("Note"), text, t("Write a note…"), 3);
                if *stale {
                    ui.label(t("The PDF preview changed; load it again."));
                }
                let ready = !*stale && !text.trim().is_empty();
                let (cancel, save) =
                    crate::components::dialog_footer(ui, t("Cancel"), t("Save annotation"), crate::components::Confirm::Primary, ready);
                if *focus {
                    save.request_focus();
                    *focus = false;
                }
                if cancel.clicked() {
                    cancelled = true;
                }
                if save.clicked() && ready {
                    result =
                        Some(AppDialogResult::AddPdfAnnotation { generation: *generation, page: *page, rect: *rect, text: text.trim().to_owned() });
                }
            }
            AppDialog::SuggestEdit { scope, file, start, end, original, replacement, note, focus } => {
                ui.set_max_width(560.0);
                ui.label(
                    egui::RichText::new(t(
                        "Creates a suggestion for the selected text. The file does not change until you accept the suggestion in Comments.",
                    ))
                    .small()
                    .weak(),
                );
                ui.label(egui::RichText::new(format!("{file} · {}–{}", *start + 1, *end)).small().weak());
                ui.label(crate::fonts::semibold(t("Original")).strong());
                egui::ScrollArea::vertical().id_salt("suggest-original").max_height(100.0).show(ui, |ui| {
                    ui.add(egui::Label::new(egui::RichText::new(original.as_str()).text_style(crate::fonts::code_small())).selectable(true).wrap());
                });
                ui.label(crate::fonts::semibold(t("Suggested replacement")).strong());
                crate::components::multiline_field(ui, t("Suggested replacement"), replacement, t("Write the replacement text"), 4);
                ui.label(crate::fonts::semibold(t("Note (optional)")).strong());
                crate::components::multiline_field(ui, t("Note (optional)"), note, t("Add a note for reviewers"), 2);
                crate::theme::divider(ui);
                ui.label(crate::fonts::semibold(t("Diff")).strong());
                egui::ScrollArea::vertical().id_salt("suggest-diff").max_height(160.0).show(ui, |ui| {
                    ui.add(
                        egui::Label::new(egui::RichText::new(suggestion_diff(original, replacement)).text_style(crate::fonts::code_small()))
                            .selectable(true)
                            .wrap(),
                    );
                });
                let ready = replacement != original;
                let (cancel, save) =
                    crate::components::dialog_footer(ui, t("Cancel"), t("Save suggestion"), crate::components::Confirm::Primary, ready);
                if *focus {
                    save.request_focus();
                    *focus = false;
                }
                if cancel.clicked() {
                    cancelled = true;
                }
                if save.clicked() && ready {
                    result = Some(AppDialogResult::AddSuggestion {
                        scope: scope.clone(),
                        file: file.clone(),
                        start: *start,
                        end: *end,
                        original: original.clone(),
                        replacement: replacement.clone(),
                        note: note.clone(),
                    });
                }
            }
            AppDialog::Diagnostic { help, ai, focus } => {
                ui.set_max_width(460.0);
                ui.label(crate::fonts::semibold(format!("{}:{}", help.file.display(), help.line)).strong());
                let explanation = ui.label(&help.explanation);
                ui.ctx().accesskit_node_builder(explanation.id, |node| node.set_live(egui::accesskit::Live::Polite));
                ui.add_space(crate::theme::spacing::XS);
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(if help.line_text.is_empty() { t("(source line not available)") } else { &help.line_text }).monospace(),
                    )
                    .selectable(true)
                    .wrap_mode(egui::TextWrapMode::Extend),
                );
                ui.add_space(crate::theme::spacing::XS);
                if let Some(fix) = &help.suggestion {
                    ui.label(crate::i18n::tf(
                        "Replace “{before}” with “{after}”.",
                        &[("before", &fix.before.to_string()), ("after", &fix.after.to_string())],
                    ));
                    let apply = crate::components::button(ui, t("Apply suggestion"), crate::components::Kind::Primary);
                    if *focus && !matches!(ai, crate::AiState::Preview { .. }) {
                        apply.request_focus();
                        *focus = false;
                    }
                    if apply.clicked() {
                        result = Some(AppDialogResult::Diagnostic(DiagnosticAction::Apply));
                    }
                } else {
                    ui.label(egui::RichText::new(t("No safe automatic fix. Edit the source line, then compile again.")).weak());
                }
                crate::theme::divider(ui);
                ui.label(crate::fonts::semibold(t("AI explanation (optional)")).strong());
                ui.label(
                    egui::RichText::new(
                        t("Sends only the problem, relative file name, line and source excerpt to the provider you chose. No full project files, log or settings. The authentication key, if used, comes from the environment or system keychain and goes in the provider authentication header, not the preview. The answer is text only and is never applied to the document."),
                    )
                    .small()
                    .weak(),
                );
                match ai {
                    crate::AiState::Idle => {
                        let ask = crate::components::button(ui, t("Ask AI…"), crate::components::Kind::Secondary);
                        if *focus {
                            ask.request_focus();
                            *focus = false;
                        }
                        if ask.clicked() {
                            result = Some(AppDialogResult::Diagnostic(DiagnosticAction::Preview));
                        }
                    }
                    crate::AiState::Preview { content, provider, model, credential, grant, send_view } => {
                        ui.label(crate::i18n::tf(
                            "Sends to {provider} ({model}). This exact request will be sent:",
                            &[("provider", &provider.to_string()), ("model", &model.to_string())],
                        ));
                        ui.label(crate::ai_flow::credential_label(credential));
                        let opening = ai_preview_opening(ui, *send_view, *focus);
                        egui::ScrollArea::vertical().id_salt("ai-request-preview").max_height(140.0).show(ui, |ui| {
                            let preview = ui.add(
                                egui::Label::new(egui::RichText::new(content.as_str()).text_style(crate::fonts::code_small()))
                                    .selectable(true)
                                    .wrap(),
                            );
                            if opening {
                                preview.request_focus();
                            }
                        });
                        *focus = false;
                        ui.horizontal_wrapped(|ui| {
                            if ai_send_button(ui, *send_view, opening) {
                                result = Some(AppDialogResult::Diagnostic(DiagnosticAction::Send(grant.clone())));
                            }
                            if crate::components::button(ui, t("Cancel AI request"), crate::components::Kind::Ghost).clicked() {
                                result = Some(AppDialogResult::Diagnostic(DiagnosticAction::CancelAi));
                            }
                        });
                    }
                    crate::AiState::Running => {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(t("Waiting for the provider…"));
                            let cancel = crate::components::button(ui, t("Cancel AI request"), crate::components::Kind::Ghost);
                            if *focus {
                                cancel.request_focus();
                                *focus = false;
                            }
                            if cancel.clicked() {
                                result = Some(AppDialogResult::Diagnostic(DiagnosticAction::CancelAi));
                            }
                        });
                    }
                    crate::AiState::Result(text) => {
                        let label = ui.label(crate::fonts::semibold(t("AI explanation (unverified)")).strong());
                        ui.ctx().accesskit_node_builder(label.id, |node| node.set_live(egui::accesskit::Live::Polite));
                        egui::ScrollArea::vertical().id_salt("ai-answer").max_height(220.0).show(ui, |ui| {
                            ui.add(egui::Label::new(text.as_str()).selectable(true).wrap());
                        });
                        let dismiss = crate::components::button(ui, t("Dismiss AI answer"), crate::components::Kind::Ghost);
                        if *focus {
                            dismiss.request_focus();
                            *focus = false;
                        }
                        if dismiss.clicked() {
                            result = Some(AppDialogResult::Diagnostic(DiagnosticAction::CancelAi));
                        }
                    }
                    crate::AiState::Error(error) => {
                        ui.label(egui::RichText::new(error.as_str()).color(crate::theme::error(ui)));
                        let back = crate::components::button(ui, t("Back"), crate::components::Kind::Ghost);
                        if *focus {
                            back.request_focus();
                            *focus = false;
                        }
                        if back.clicked() {
                            result = Some(AppDialogResult::Diagnostic(DiagnosticAction::CancelAi));
                        }
                    }
                }
                *focus = false;
            }
            AppDialog::Spelling { issues, languages, language, path, focus } => {
                ui.label(
                    egui::RichText::new(t("Checked with the local aspell command. Suggestions are never applied automatically.")).small().weak(),
                );
                if let Some(path) = path {
                    ui.label(egui::RichText::new(crate::i18n::tf("Checked {path}", &[("path", &path.to_string())])).weak());
                }
                ui.horizontal(|ui| {
                    ui.label(t("Language"));
                    let mut chosen = language.clone();
                    let mut entries = vec![Entry::new(None, t("Default"))];
                    entries.extend(languages.iter().map(|item| Entry::new(Some(item.clone()), item.clone())));
                    if crate::components::select(ui, t("Language"), &mut chosen, &entries) {
                        result = Some(AppDialogResult::Spelling(SpellAction::Language(chosen.clone())));
                    }
                    *language = chosen;
                });
                if issues.is_empty() {
                    ui.label(t("No possible spelling issues."));
                }
                egui::ScrollArea::vertical().id_salt("spell-list").max_height(360.0).show(ui, |ui| {
                    for (index, issue) in issues.iter().enumerate() {
                        ui.horizontal(|ui| {
                            let location = crate::components::button_with(
                                ui,
                                &format!("{}:{}", issue.line, issue.column),
                                crate::components::Kind::Ghost,
                                None,
                                crate::components::Density::Compact,
                                true,
                            );
                            location
                                .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tf("Go to {word}", &[("word", &issue.word)])));
                            if location.clicked() {
                                result = Some(AppDialogResult::Spelling(SpellAction::GoTo(index)));
                            }
                            ui.label(crate::fonts::semibold(&issue.word).strong());
                        });
                        ui.horizontal_wrapped(|ui| {
                            for suggestion in &issue.suggestions {
                                if crate::components::button_with(
                                    ui,
                                    suggestion,
                                    crate::components::Kind::Secondary,
                                    None,
                                    crate::components::Density::Compact,
                                    true,
                                )
                                .clicked()
                                {
                                    result = Some(AppDialogResult::Spelling(SpellAction::Apply(index, suggestion.clone())));
                                }
                            }
                            if crate::components::button_with(
                                ui,
                                t("Ignore"),
                                crate::components::Kind::Secondary,
                                None,
                                crate::components::Density::Compact,
                                true,
                            )
                            .clicked()
                            {
                                result = Some(AppDialogResult::Spelling(SpellAction::Ignore(index, issue.word.clone(), false)));
                            }
                            if crate::components::button_with(
                                ui,
                                t("Ignore all"),
                                crate::components::Kind::Secondary,
                                None,
                                crate::components::Density::Compact,
                                true,
                            )
                            .clicked()
                            {
                                result = Some(AppDialogResult::Spelling(SpellAction::Ignore(index, issue.word.clone(), true)));
                            }
                            if crate::components::button_with(
                                ui,
                                t("Add to dictionary"),
                                crate::components::Kind::Secondary,
                                None,
                                crate::components::Density::Compact,
                                true,
                            )
                            .clicked()
                            {
                                result = Some(AppDialogResult::Spelling(SpellAction::AddWord(issue.word.clone())));
                            }
                        });
                        crate::theme::divider(ui);
                    }
                });
                let recheck = crate::components::button(ui, t("Recheck"), crate::components::Kind::Secondary);
                if *focus {
                    recheck.request_focus();
                    *focus = false;
                }
                if recheck.clicked() {
                    result = Some(AppDialogResult::Spelling(SpellAction::Recheck));
                }
            }
            AppDialog::Settings { prefs, focus } => {
                // Fixed size: the page column scrolls, so switching tabs never resizes the dialog
                // and the buttons stay in place.
                // The large dialog width (720) of docs/UI-PLAN.vi.md §2.4.
                let mut focus_tab = std::mem::take(focus);
                let mut page_action = None;
                ui.set_width(720.0);
                ui.allocate_ui_with_layout(egui::vec2(720.0, 320.0), egui::Layout::left_to_right(egui::Align::Min), |ui| {
                    ui.set_height(320.0);
                    ui.vertical(|ui| {
                        ui.set_width(200.0);
                        ui.spacing_mut().item_spacing.y = 0.0;
                        for tab in SettingsTab::ALL {
                            let row = crate::widgets::Row::new(t(tab.label())).icon(tab.icon()).selected(prefs.tab == tab);
                            let response = crate::widgets::row(ui, row).response;
                            if focus_tab {
                                response.request_focus();
                                focus_tab = false;
                            }
                            if response.clicked() {
                                prefs.tab = tab;
                            }
                        }
                    });
                    // The navigation and the page are two columns with a hairline between them.
                    ui.add_space(crate::theme::spacing::SM);
                    crate::theme::vdivider(ui, 320.0);
                    ui.add_space(crate::theme::spacing::SM);
                    ui.vertical(|ui| {
                        ui.set_width(500.0);
                        crate::components::section_title(ui, t(prefs.tab.label()));
                        ui.add_space(crate::theme::spacing::SM);
                        egui::ScrollArea::vertical().id_salt("settings-page").auto_shrink([false, true]).max_height(280.0).show(ui, |ui| {
                            page_action = settings_page(ui, prefs);
                        });
                    });
                });
                crate::theme::divider(ui);
                ui.add_space(crate::theme::spacing::SM);
                let (cancel, save) = crate::components::dialog_footer(ui, t("Cancel"), t("Save"), crate::components::Confirm::Primary, true);
                if cancel.clicked() {
                    cancelled = true;
                }
                if save.clicked() {
                    result = Some(AppDialogResult::Settings(Box::new(prefs.clone())));
                } else if let Some(action) = page_action {
                    result = Some(action);
                }
            }
            AppDialog::RenameProject { id, title, focus } => {
                ui.label(
                    egui::RichText::new(t("Changes the name shown in the project list. The folder and its files keep their names.")).small().weak(),
                );
                ui.add_space(crate::theme::spacing::SM);
                let enter = crate::components::field(
                    ui,
                    t("Project name"),
                    title,
                    crate::components::FieldOptions { width: Some(320.0), focus: std::mem::take(focus), ..Default::default() },
                )
                .submitted;
                ui.add_space(crate::theme::spacing::SM);
                let valid = !title.trim().is_empty();
                let (cancel, rename) = crate::components::dialog_footer(ui, t("Cancel"), t("Rename"), crate::components::Confirm::Primary, valid);
                if cancel.clicked() {
                    cancelled = true;
                }
                if (rename.clicked() || (enter && valid)) && result.is_none() {
                    result = Some(AppDialogResult::RenameProject(id.clone(), title.trim().to_owned()));
                }
            }
            AppDialog::FileComparison { ours, theirs, dirty } => {
                if *dirty {
                    crate::components::section_title(ui, t("The file changed on disk. Choose what to keep; a newer disk edit is refused."));
                } else {
                    crate::components::section_title(ui, t("Read-only snapshot. Nothing is saved or applied."));
                }
                for (label, text) in [("Editor buffer", ours), ("File on disk", theirs)] {
                    crate::components::source_snapshot(ui, t(label), text);
                }
                if *dirty {
                    ui.horizontal_wrapped(|ui| {
                        if crate::components::button(ui, t("Keep my version"), crate::components::Kind::Primary).clicked() {
                            result = Some(AppDialogResult::Conflict(theirs.clone(), ConflictAction::KeepMine));
                        }
                        if crate::components::button(ui, t("Save my version as copy"), crate::components::Kind::Secondary).clicked() {
                            result = Some(AppDialogResult::Conflict(theirs.clone(), ConflictAction::SaveCopy));
                        }
                        if crate::components::button(ui, t("Merge…"), crate::components::Kind::Secondary).clicked() {
                            result = Some(AppDialogResult::Conflict(theirs.clone(), ConflictAction::Merge));
                        }
                        if crate::components::button(ui, t("Use disk version"), crate::components::Kind::Danger).clicked() {
                            result = Some(AppDialogResult::Conflict(theirs.clone(), ConflictAction::TakeDisk));
                        }
                    });
                }
            }
            AppDialog::MergePreview { merged, conflict, token } => {
                if *conflict {
                    ui.label(egui::RichText::new(t("Conflicts need a manual choice; the merge was not applied.")).color(crate::theme::error(ui)));
                } else {
                    ui.label(t("The changes merge cleanly."));
                }
                egui::ScrollArea::vertical().id_salt("merge-preview").max_height(320.0).show(ui, |ui| {
                    ui.add(egui::Label::new(egui::RichText::new(merged.as_str()).monospace().small()).wrap());
                });
                ui.label(egui::RichText::new(t("Only the editor buffer changes; saving writes it.")).small().weak());
                let (cancel, apply) =
                    crate::components::dialog_footer(ui, t("Cancel"), t("Apply merge"), crate::components::Confirm::Primary, !*conflict);
                if cancel.clicked() {
                    cancelled = true;
                }
                if apply.clicked() && !*conflict {
                    result = Some(AppDialogResult::MergeApply(*token));
                }
            }
            AppDialog::TableDesigner { state, typst } => {
                state.resize(state.rows, state.cols);
                for (label, add, remove) in [("Rows", "Add row", "Remove row"), ("Columns", "Add column", "Remove column")] {
                    ui.horizontal(|ui| {
                        ui.label(format!("{}: {}", t(label), if label == "Rows" { state.rows } else { state.cols }));
                        let (rows, cols) = (state.rows, state.cols);
                        if crate::components::button_icon(ui, t(remove), crate::components::Kind::Ghost, crate::icons::MINUS).clicked() {
                            if label == "Rows" {
                                state.resize(rows.saturating_sub(1), cols);
                            } else {
                                state.resize(rows, cols.saturating_sub(1));
                            }
                        }
                        if crate::components::button_icon(ui, t(add), crate::components::Kind::Ghost, crate::icons::PLUS).clicked() {
                            if label == "Rows" {
                                state.resize(rows + 1, cols);
                            } else {
                                state.resize(rows, cols + 1);
                            }
                        }
                    });
                }
                crate::components::checkbox(ui, t("Header row"), &mut state.header);
                if !*typst {
                    crate::components::checkbox(ui, t("Booktabs rules (requires booktabs)"), &mut state.booktabs);
                }
                ui.label(t("Caption"));
                crate::components::field(ui, t("Caption"), &mut state.caption, crate::components::FieldOptions::default());
                ui.label(t("Label"));
                crate::components::field(ui, t("Label"), &mut state.label, crate::components::FieldOptions { mono: true, ..Default::default() });
                state.resize(state.rows, state.cols);
                egui::ScrollArea::vertical().id_salt("table-designer-cells").max_height(220.0).show(ui, |ui| {
                    egui::Grid::new("table-designer-grid").num_columns(state.cols).show(ui, |ui| {
                        for row in 0..state.rows {
                            for column in 0..state.cols {
                                let label = tf("Cell {row} {column}", &[("row", &(row + 1).to_string()), ("column", &(column + 1).to_string())]);
                                crate::components::field(
                                    ui,
                                    &label,
                                    &mut state.cells[row][column],
                                    crate::components::FieldOptions { chars: Some(10), ..Default::default() },
                                );
                            }
                            ui.end_row();
                        }
                    });
                });
                ui.label(t("Paste CSV or TSV"));
                crate::components::multiline_field(ui, t("Paste CSV or TSV"), &mut state.paste, t("Paste rows and columns here"), 3);
                if crate::components::button(ui, t("Fill table from pasted text"), crate::components::Kind::Secondary).clicked() {
                    match crate::designers::parse_table(&state.paste) {
                        Ok(rows) if !rows.is_empty() => {
                            state.resize(rows.len(), rows[0].len());
                            state.cells = rows;
                            state.paste_error = None;
                        }
                        Ok(_) => state.paste_error = Some(t("Paste at least one row.").to_owned()),
                        Err(error) => state.paste_error = Some(error),
                    }
                }
                if let Some(error) = &state.paste_error {
                    ui.label(egui::RichText::new(error.as_str()).small().color(crate::theme::error(ui)));
                }
                ui.label(t("Only new tables are built; existing source is not edited."));
                let (cancel, insert) = crate::components::dialog_footer(ui, t("Cancel"), t("Insert"), crate::components::Confirm::Primary, true);
                if cancel.clicked() {
                    cancelled = true;
                }
                if insert.clicked() {
                    result = Some(AppDialogResult::TableSnippet(state.source_for(*typst)));
                }
            }
            AppDialog::EquationDesigner { state, preview, preview_enabled, preview_held, typst } => {
                ui.label(t("Formula"));
                crate::components::field(
                    ui,
                    t("Formula"),
                    &mut state.formula,
                    crate::components::FieldOptions { mono: true, fill: true, ..Default::default() },
                );
                match preview {
                    Some(Ok(texture)) => {
                        let size = texture.size_vec2() / ui.ctx().pixels_per_point();
                        let scale = (ui.available_width() / size.x.max(1.0)).min(1.0);
                        let image = ui.add(egui::Image::new((texture.id(), egui::vec2(size.x * scale, size.y * scale))));
                        ui.ctx().accesskit_node_builder(image.id, |node| node.set_label(t("Equation preview")));
                    }
                    Some(Err(error)) => {
                        let response = ui.label(egui::RichText::new(error.as_str()).small().color(crate::theme::error(ui)));
                        ui.ctx().accesskit_node_builder(response.id, |node| node.set_live(egui::accesskit::Live::Polite));
                    }
                    None => {
                        let text = if *preview_held {
                            t("Equation preview paused. Save a changed source or reopen the project.")
                        } else if *preview_enabled {
                            t("Preview appears after a moment.")
                        } else {
                            t("Approve compiling to see equation previews")
                        };
                        ui.label(egui::RichText::new(text).small().weak());
                    }
                }
                if (*typst || state.numbered) && !state.label.trim().is_empty() {
                    ui.label(egui::RichText::new(tf("Equation label: {label}", &[("label", state.label.trim())])).small().weak());
                }
                if *typst {
                    ui.label(t("Label"));
                    crate::components::field(ui, t("Label"), &mut state.label, crate::components::FieldOptions { mono: true, ..Default::default() });
                } else {
                    crate::components::checkbox(ui, t("Numbered equation"), &mut state.numbered);
                    if state.numbered {
                        ui.label(t("Label"));
                        crate::components::field(
                            ui,
                            t("Label"),
                            &mut state.label,
                            crate::components::FieldOptions { mono: true, ..Default::default() },
                        );
                    }
                }
                ui.label(t("Only a new equation is inserted; existing source is not edited."));
                let ready = !state.formula.trim().is_empty();
                let (cancel, insert) = crate::components::dialog_footer(ui, t("Cancel"), t("Insert"), crate::components::Confirm::Primary, ready);
                if cancel.clicked() {
                    cancelled = true;
                }
                if insert.clicked() {
                    result = Some(AppDialogResult::EquationSnippet(state.source_for(*typst)));
                }
            }
            AppDialog::FigureDesigner { state, root } => {
                ui.label(t("Image"));
                crate::components::field(
                    ui,
                    t("Image"),
                    &mut state.path,
                    crate::components::FieldOptions { mono: true, fill: true, ..Default::default() },
                );
                if crate::components::button(ui, t("Choose image…"), crate::components::Kind::Secondary).clicked()
                    && let Some(file) = rfd::FileDialog::new().add_filter(t("Images"), &["png", "jpg", "jpeg", "pdf", "svg", "eps"]).pick_file()
                {
                    state.path = file
                        .strip_prefix(root)
                        .map(|relative| relative.to_string_lossy().into_owned())
                        .unwrap_or_else(|_| file.display().to_string());
                }
                ui.label(t("Caption"));
                crate::components::field(ui, t("Caption"), &mut state.caption, crate::components::FieldOptions::default());
                ui.label(t("Label"));
                crate::components::field(ui, t("Label"), &mut state.label, crate::components::FieldOptions { mono: true, ..Default::default() });
                let entries = [
                    pho_ui::contract::Entry::new(0_u32, t("Full width").to_owned()),
                    pho_ui::contract::Entry::new(1_u32, t("Half width").to_owned()),
                    pho_ui::contract::Entry::new(2_u32, t("Natural size").to_owned()),
                ];
                let mut width = u32::from(state.width);
                ui.label(t("Width"));
                crate::components::select(ui, t("Width"), &mut width, &entries);
                state.width = width.min(2) as u8;
                let path_ok = state.relative_path().is_some();
                if !state.path.trim().is_empty() && !path_ok {
                    let response = ui.label(egui::RichText::new(t("Choose an image inside the project folder.")).color(crate::theme::error(ui)));
                    ui.ctx().accesskit_node_builder(response.id, |node| node.set_live(egui::accesskit::Live::Polite));
                }
                ui.label(t("Only a new figure is inserted; existing source is not edited."));
                let (cancel, insert) = crate::components::dialog_footer(ui, t("Cancel"), t("Insert"), crate::components::Confirm::Primary, path_ok);
                if cancel.clicked() {
                    cancelled = true;
                }
                if insert.clicked() && path_ok {
                    result = Some(AppDialogResult::FigureSnippet(state.path.trim().to_owned(), state.source()));
                }
            }
            AppDialog::Preflight { issues, ignored, pdf, has_pdf, pdf_validation, pdf_busy, pdf_progress, profile } => {
                if issues.is_empty() {
                    ui.label(t("No unresolved citations, references or figures found."));
                } else {
                    egui::ScrollArea::vertical().id_salt("preflight-issues").max_height(320.0).show(ui, |ui| {
                        for issue in issues {
                            let label = match issue.file.as_ref() {
                                Some(file) => {
                                    let name = file.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
                                    format!("{} · {name}:{}", issue.message, issue.line)
                                }
                                None => issue.message.clone(),
                            };
                            let icon = if issue.file.is_some() { crate::icons::ERROR } else { crate::icons::INFO };
                            ui.horizontal(|ui| {
                                if crate::widgets::row(ui, crate::widgets::Row::new(&label).icon(icon)).response.clicked()
                                    && let Some(file) = &issue.file
                                {
                                    result = Some(AppDialogResult::PreflightOpen(file.clone(), issue.line));
                                }
                                if let Some((start, end)) = issue.line_range
                                    && let Some(file) = &issue.file
                                    && crate::components::button(ui, t("Check with AI"), crate::components::Kind::Ghost).clicked()
                                {
                                    result = Some(AppDialogResult::PreflightRewrite(file.clone(), start, end));
                                }
                                if let Some(rule) = &issue.rule
                                    && crate::components::button(ui, t("Ignore rule"), crate::components::Kind::Ghost).clicked()
                                {
                                    result = Some(AppDialogResult::IgnoreGrammarRule(rule.clone()));
                                }
                            });
                        }
                    });
                }
                if !ignored.is_empty() {
                    crate::components::section_title(ui, t("Ignored grammar rules"));
                    for rule in ignored {
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(rule.as_str()).small().weak());
                            if crate::components::button(ui, t("Restore"), crate::components::Kind::Ghost).clicked() {
                                result = Some(AppDialogResult::RestoreGrammarRule(rule.clone()));
                            }
                        });
                    }
                }
                if let Some(report) = pdf {
                    crate::components::section_title(ui, t("PDF details"));
                    ui.label(
                        egui::RichText::new(tf(
                            "PDF: {pages} page(s), {kb} KB",
                            &[("pages", &report.pages.to_string()), ("kb", &(report.bytes / 1024).to_string())],
                        ))
                        .small(),
                    );
                    if let Some((width, height)) = report.page_size {
                        ui.label(
                            egui::RichText::new(tf(
                                "First page: {width} × {height} pt",
                                &[("width", &width.to_string()), ("height", &height.to_string())],
                            ))
                            .small(),
                        );
                    }
                    for (label, value) in
                        [("Title", &report.title), ("Author", &report.author), ("Creator", &report.creator), ("Producer", &report.producer)]
                    {
                        if let Some(value) = value {
                            ui.label(egui::RichText::new(format!("{}: {value}", t(label))).small());
                        }
                    }
                    let fonts = if report.fonts.is_empty() { t("No fonts listed.").to_owned() } else { report.fonts.join(", ") };
                    ui.label(egui::RichText::new(tf("Fonts: {fonts}", &[("fonts", &fonts)])).small());
                }
                if *has_pdf {
                    crate::components::section_title(ui, t("PDF conformance check"));
                    ui.label(
                        egui::RichText::new(t("Rule-based validator: it checks only the implemented profile rules and is not a certification."))
                            .small()
                            .weak(),
                    );
                    ui.label(t("Validation profile"));
                    ui.horizontal(|ui| {
                        let entries: Vec<Entry<usize>> = crate::editor::PDF_VALIDATION_PROFILES
                            .iter()
                            .enumerate()
                            .map(|(index, (_, label))| Entry::new(index, (*label).to_owned()))
                            .collect();
                        let mut chosen = crate::editor::PDF_VALIDATION_PROFILES.iter().position(|(id, _)| *id == profile.as_str()).unwrap_or(0);
                        let before = chosen;
                        crate::components::select(ui, t("Validation profile"), &mut chosen, &entries);
                        if chosen != before
                            && let Some((id, _)) = crate::editor::PDF_VALIDATION_PROFILES.get(chosen)
                        {
                            *profile = (*id).to_owned();
                        }
                        if crate::components::button_with(
                            ui,
                            t("Validate PDF"),
                            crate::components::Kind::Secondary,
                            None,
                            crate::components::Density::Regular,
                            !*pdf_busy,
                        )
                        .clicked()
                            && let Some((id, _)) = crate::editor::PDF_VALIDATION_PROFILES.get(chosen)
                        {
                            *profile = (*id).to_owned();
                            result = Some(AppDialogResult::PreflightValidatePdf((*id).to_owned()));
                        }
                        if *pdf_busy && crate::components::button(ui, t("Cancel"), crate::components::Kind::Ghost).clicked() {
                            result = Some(AppDialogResult::PreflightCancelPdf);
                        }
                    });
                    if *pdf_busy && let Some(progress) = pdf_progress {
                        ui.label(egui::RichText::new(progress.as_str()).small().weak());
                    }
                    if let Some(validation) = pdf_validation {
                        if let Some(error) = &validation.error {
                            let response = ui.label(egui::RichText::new(error.as_str()).small().color(crate::theme::error(ui)));
                            ui.ctx().accesskit_node_builder(response.id, |node| node.set_live(egui::accesskit::Live::Polite));
                        } else {
                            let verdict =
                                if validation.compliant { t("No failures in implemented rules") } else { t("Validation reported failures") };
                            ui.label(
                                egui::RichText::new(tf(
                                    "{profile}: {verdict} ({passed}/{total} rules passed)",
                                    &[
                                        ("profile", &validation.profile),
                                        ("verdict", verdict),
                                        ("passed", &validation.passed.to_string()),
                                        ("total", &validation.total.to_string()),
                                    ],
                                ))
                                .small(),
                            );
                            if validation.failed > 0 {
                                ui.label(
                                    egui::RichText::new(tf("{count} rule(s) failed", &[("count", &validation.failed.to_string())])).small().weak(),
                                );
                            }
                            for failure in &validation.failures {
                                ui.add(egui::Label::new(egui::RichText::new(failure.as_str()).monospace().small()).wrap());
                            }
                        }
                    }
                }
                ui.label(egui::RichText::new(t("Conservative source scan; it does not prove the PDF is submission-ready.")).small().weak());
            }
            AppDialog::Git {
                available,
                repository,
                status,
                history,
                diff,
                staged,
                branch,
                branches,
                choice,
                remote_branches,
                remote_choice,
                remotes,
                upstream,
                network_running,
                forge_preview,
                forge_status,
                forge_error,
                forge_running,
                dirty,
                message,
                new_branch,
                focus,
            } => {
                if !*available {
                    ui.label(t("Git is not installed. Install it and reopen this dialog."));
                } else if !*repository {
                    ui.label(t("This project is not a Git repository. Creating one initializes local .git metadata."));
                    ui.label(
                        egui::RichText::new(t(
                            "Commit records staged changes. Fetch, Push and remote branch deletion are separate, confirmed network actions.",
                        ))
                        .small()
                        .weak(),
                    );
                    if crate::components::button(ui, t("Create repository"), crate::components::Kind::Secondary).clicked() {
                        result = Some(AppDialogResult::GitInit);
                    }
                } else {
                    crate::components::section_title(ui, t("Status"));
                    egui::ScrollArea::vertical().id_salt("git-status").max_height(240.0).show(ui, |ui| {
                        let text = if status.is_empty() { t("Working tree clean.") } else { status.as_str() };
                        ui.add(egui::Label::new(egui::RichText::new(text).monospace().small()).wrap());
                    });
                    if !diff.is_empty() {
                        crate::components::section_title(ui, t("Diff"));
                        egui::ScrollArea::vertical().id_salt("git-diff").max_height(200.0).show(ui, |ui| {
                            ui.add(egui::Label::new(egui::RichText::new(diff.as_str()).monospace().small()).wrap());
                        });
                    }
                    if !staged.is_empty() {
                        crate::components::section_title(ui, t("Staged diff"));
                        egui::ScrollArea::vertical().id_salt("git-staged").max_height(200.0).show(ui, |ui| {
                            ui.add(egui::Label::new(egui::RichText::new(staged.as_str()).monospace().small()).wrap());
                        });
                    }
                    crate::components::section_title(ui, t("Branch"));
                    ui.label(tf("Current branch: {branch}", &[("branch", branch)]));
                    if !branches.is_empty() {
                        let entries: Vec<Entry<u32>> =
                            branches.iter().enumerate().map(|(index, name)| Entry::new(index as u32, name.clone())).collect();
                        let mut chosen = (*choice as u32).min(branches.len() as u32 - 1);
                        ui.horizontal(|ui| {
                            crate::components::select(ui, t("Branch"), &mut chosen, &entries);
                            *choice = chosen as usize;
                            let selected = branches.get(chosen as usize).cloned().unwrap_or_default();
                            if crate::components::button(ui, t("Switch branch"), crate::components::Kind::Secondary).clicked() && selected != *branch
                            {
                                result = Some(AppDialogResult::GitSwitchBranch(selected.clone()));
                            }
                            let deletable = selected != *branch && !*network_running;
                            if crate::components::button_with(
                                ui,
                                t("Delete branch"),
                                crate::components::Kind::Secondary,
                                None,
                                crate::components::Density::Regular,
                                deletable,
                            )
                            .clicked()
                            {
                                result = Some(AppDialogResult::GitDeleteBranch(selected));
                            }
                        });
                    }
                    ui.horizontal(|ui| {
                        crate::components::field(
                            ui,
                            t("New branch"),
                            new_branch,
                            crate::components::FieldOptions { fill: true, ..Default::default() },
                        );
                        let ready = !new_branch.trim().is_empty() && !*network_running;
                        if crate::components::button_with(
                            ui,
                            t("Create branch"),
                            crate::components::Kind::Secondary,
                            None,
                            crate::components::Density::Regular,
                            ready,
                        )
                        .clicked()
                        {
                            result = Some(AppDialogResult::GitCreateBranch(new_branch.trim().to_owned()));
                        }
                    });
                    if *dirty {
                        ui.label(egui::RichText::new(t("Save or discard unsaved changes before switching branches.")).small().weak());
                    }
                    crate::components::section_title(ui, t("Remotes"));
                    if remotes.is_empty() {
                        ui.label(egui::RichText::new(t("No remotes configured.")).small().weak());
                    } else {
                        for (name, url) in remotes {
                            ui.label(egui::RichText::new(format!("{name} · {url}")).small().weak());
                        }
                    }
                    crate::components::section_title(ui, t("Pull request"));
                    if forge_preview["supported"] == true {
                        let forge = forge_preview["forge"].as_str().unwrap_or("forge");
                        let forge_label = if forge == "github" { "GitHub" } else { "GitLab" };
                        let program = forge_preview["program"].as_str().unwrap_or("gh");
                        let command = forge_preview["command"].as_str().unwrap_or("");
                        ui.label(
                            egui::RichText::new(tf("{forge} pull request via {program}", &[("forge", forge_label), ("program", program)]))
                                .small()
                                .weak(),
                        );
                        ui.label(egui::RichText::new(tf("Runs: {command}", &[("command", command)])).small().weak());
                        ui.label(
                            egui::RichText::new(tf("Uses the machine's {program} credentials; nothing is stored here.", &[("program", program)]))
                                .small()
                                .weak(),
                        );
                        let available = forge_preview["available"] == true;
                        if !available {
                            ui.label(
                                egui::RichText::new(tf("{program} is not installed.", &[("program", program)]))
                                    .small()
                                    .color(crate::theme::warning(ui)),
                            );
                        }
                        if *forge_running {
                            ui.horizontal(|ui| {
                                ui.spinner();
                                ui.label(egui::RichText::new(t("Checking pull request…")).small().weak());
                                if crate::components::button(ui, t("Cancel pull request check"), crate::components::Kind::Ghost).clicked() {
                                    result = Some(AppDialogResult::GitForgeCancel);
                                }
                            });
                        } else if available
                            && !*network_running
                            && crate::components::button(ui, t("Check pull request"), crate::components::Kind::Secondary).clicked()
                        {
                            result = Some(AppDialogResult::GitForgeCheck);
                        }
                        if let Some(error) = forge_error {
                            let response = ui.colored_label(crate::theme::error(ui), error);
                            ui.ctx().accesskit_node_builder(response.id, |node| node.set_live(egui::accesskit::Live::Polite));
                        }
                        if let Some(status) = forge_status {
                            let number = status["number"].as_u64().map(|number| format!("#{number}")).unwrap_or_default();
                            let title = status["title"].as_str().unwrap_or("");
                            ui.label(crate::fonts::semibold(format!("{number} {title}").trim()).strong());
                            let state = status["state"].as_str().unwrap_or("");
                            let review = status["review"].as_str().unwrap_or("");
                            if !state.is_empty() || !review.is_empty() {
                                let meta = [state, review, status["host"].as_str().unwrap_or("")]
                                    .into_iter()
                                    .filter(|part| !part.is_empty())
                                    .collect::<Vec<_>>()
                                    .join(" · ");
                                ui.label(egui::RichText::new(meta).small().weak());
                            }
                            if let Some(url) = status["url"].as_str().filter(|url| !url.is_empty()) {
                                ui.add(egui::Label::new(egui::RichText::new(url).small()).selectable(true).wrap());
                                if crate::components::button_with(
                                    ui,
                                    t("Copy PR link"),
                                    crate::components::Kind::Ghost,
                                    None,
                                    crate::components::Density::Compact,
                                    true,
                                )
                                .clicked()
                                {
                                    ui.ctx().copy_text(url.to_owned());
                                }
                            }
                            let checks: Vec<&str> = status["checks"].as_array().into_iter().flatten().filter_map(serde_json::Value::as_str).collect();
                            if checks.is_empty() {
                                ui.label(egui::RichText::new(t("No checks reported.")).small().weak());
                            } else {
                                for check in checks {
                                    ui.label(egui::RichText::new(check).small().monospace());
                                }
                            }
                        }
                    } else {
                        ui.label(
                            egui::RichText::new(forge_preview["message"].as_str().unwrap_or(t("No supported forge remote is configured.")))
                                .small()
                                .weak(),
                        );
                    }
                    crate::components::section_title(ui, t("Remote branches"));
                    if remote_branches.is_empty() {
                        ui.label(egui::RichText::new(t("No remote branches.")).small().weak());
                    } else {
                        let entries: Vec<Entry<u32>> =
                            remote_branches.iter().enumerate().map(|(index, name)| Entry::new(index as u32, name.clone())).collect();
                        let mut chosen = (*remote_choice as u32).min(remote_branches.len() as u32 - 1);
                        ui.horizontal(|ui| {
                            crate::components::select(ui, t("Remote branch"), &mut chosen, &entries);
                            *remote_choice = chosen as usize;
                            let selected = remote_branches.get(chosen as usize).cloned().unwrap_or_default();
                            let deletable = !selected.is_empty() && !*network_running;
                            if crate::components::button_with(
                                ui,
                                t("Delete remote branch"),
                                crate::components::Kind::Danger,
                                None,
                                crate::components::Density::Regular,
                                deletable,
                            )
                            .clicked()
                                && let Some((remote, branch)) = selected.split_once('/')
                            {
                                result = Some(AppDialogResult::GitDeleteRemoteBranch(remote.to_owned(), branch.to_owned()));
                            }
                        });
                    }
                    if let Some((name, ahead, behind)) = upstream {
                        ui.label(
                            egui::RichText::new(tf(
                                "Upstream: {branch} ({ahead} ahead, {behind} behind)",
                                &[("branch", name), ("ahead", &ahead.to_string()), ("behind", &behind.to_string())],
                            ))
                            .small()
                            .weak(),
                        );
                    }
                    crate::components::section_title(ui, t("Recent commits"));
                    egui::ScrollArea::vertical().id_salt("git-history").max_height(120.0).show(ui, |ui| {
                        let text = if history.is_empty() { t("No commits yet.") } else { history.as_str() };
                        ui.add(egui::Label::new(egui::RichText::new(text).monospace().small()).wrap());
                    });
                    if *network_running {
                        ui.label(egui::RichText::new(t("A network Git operation is running…")).small().weak());
                        if crate::components::button(ui, t("Cancel network operation"), crate::components::Kind::Secondary).clicked() {
                            result = Some(AppDialogResult::GitCancelNetwork);
                        }
                    } else {
                        ui.horizontal(|ui| {
                            if crate::components::button(ui, t("Fetch"), crate::components::Kind::Secondary).clicked() {
                                result = Some(AppDialogResult::GitFetch);
                            }
                            if crate::components::button(ui, t("Push"), crate::components::Kind::Secondary).clicked() {
                                result = Some(AppDialogResult::GitPush);
                            }
                            if crate::components::button(ui, t("Ignore build artifacts"), crate::components::Kind::Secondary).clicked() {
                                result = Some(AppDialogResult::GitIgnoreArtifacts);
                            }
                        });
                    }
                    ui.label(t("Commit message"));
                    crate::components::field(
                        ui,
                        t("Commit message"),
                        message,
                        crate::components::FieldOptions { focus: std::mem::take(focus), fill: true, ..Default::default() },
                    );
                    let ready = !message.trim().is_empty();
                    let (cancel, commit) = crate::components::dialog_footer(ui, t("Cancel"), t("Commit"), crate::components::Confirm::Primary, ready);
                    if cancel.clicked() {
                        cancelled = true;
                    }
                    if commit.clicked() {
                        result = Some(AppDialogResult::GitCommit(message.clone()));
                    }
                    ui.label(
                        egui::RichText::new(t(
                            "Commit records staged changes. Fetch, Push and remote branch deletion are separate, confirmed network actions.",
                        ))
                        .small()
                        .weak(),
                    );
                }
            }
            AppDialog::References { locations, notes, show_empty } => {
                for note in notes {
                    ui.label(egui::RichText::new(note.as_str()).small().weak());
                }
                if locations.is_empty() {
                    if *show_empty {
                        ui.label(t("No references found."));
                    }
                } else {
                    egui::ScrollArea::vertical().id_salt("references-list").max_height(320.0).show(ui, |ui| {
                        for row in locations {
                            let mut text = format!("{}:{}", row.label, row.line);
                            if row.checked.is_some() {
                                text.push_str(&format!(":{}", row.column));
                                if row.declaration {
                                    text.push_str(&format!(" ({})", t("Literal definition")));
                                }
                            }
                            if crate::widgets::row(ui, crate::widgets::Row::new(&text)).response.clicked() {
                                result = Some(AppDialogResult::OpenLocation(row.path.clone(), row.line, row.column, row.checked.clone()));
                            }
                        }
                    });
                }
            }
            AppDialog::McpServer { command, audit_path, audit_lines } => {
                ui.label(t("The MCP server is read-only by default. Add --allow-write for preview/apply writes, or --allow-build --trust-project for the confirmed build tool."));
                crate::components::section_title(ui, t("Server command"));
                egui::ScrollArea::horizontal().id_salt("mcp-command").show(ui, |ui| {
                    ui.add(egui::Label::new(egui::RichText::new(command.as_str()).monospace().small()).selectable(true).wrap());
                });
                if crate::components::button(ui, t("Copy command"), crate::components::Kind::Secondary).clicked() {
                    ui.ctx().copy_text(command.clone());
                }
                crate::components::section_title(ui, t("Audit log"));
                match audit_path {
                    Some(path) => ui.label(egui::RichText::new(path.as_str()).small().weak()),
                    None => ui.label(egui::RichText::new(t("No audit log path is available.")).small().weak()),
                };
                if audit_lines.is_empty() {
                    ui.label(egui::RichText::new(t("No audit entries yet.")).small().weak());
                } else {
                    egui::ScrollArea::vertical().id_salt("mcp-audit").max_height(220.0).show(ui, |ui| {
                        for line in audit_lines {
                            ui.add(egui::Label::new(egui::RichText::new(line.as_str()).monospace().small()).selectable(true));
                        }
                    });
                }
            }
            AppDialog::RenameCitation { from, to, focus } => {
                ui.label(tf("Rename {key} in supported literal LaTeX citations and its unique bibliography definition.", &[("key", from)]));
                ui.label(t("Requires a LaTeX-only project; unsupported macro arguments are not changed."));
                ui.label(t("New citation key"));
                crate::components::field(
                    ui,
                    t("New citation key"),
                    to,
                    crate::components::FieldOptions { focus: std::mem::take(focus), mono: true, ..Default::default() },
                );
                let trimmed = to.trim();
                let valid = trimmed != from && pho_typeset_engine::Session::citation_rename_key_valid(trimmed);
                if !trimmed.is_empty() && !valid {
                    let response = ui.label(
                        egui::RichText::new(t(
                            "Use a different literal citation key without spaces, commas, TeX command characters or wildcard syntax.",
                        ))
                        .color(crate::theme::error(ui)),
                    );
                    ui.ctx().accesskit_node_builder(response.id, |node| node.set_live(egui::accesskit::Live::Polite));
                }
                ui.label(egui::RichText::new(t("Matching checked files open as unsaved buffers; disk changes only on Save.")).small().weak());
                let (cancel, rename) = crate::components::dialog_footer(ui, t("Cancel"), t("Rename"), crate::components::Confirm::Primary, valid);
                if cancel.clicked() {
                    cancelled = true;
                }
                if rename.clicked() && valid {
                    result = Some(AppDialogResult::RenameCitation(from.clone(), trimmed.to_owned()));
                }
            }
            AppDialog::ReplaceInProject { query, replacement, regex, focus } => {
                ui.label(t("Find"));
                crate::components::field(
                    ui,
                    t("Find"),
                    query,
                    crate::components::FieldOptions { focus: std::mem::take(focus), mono: true, fill: true, ..Default::default() },
                );
                ui.label(t("Replace with"));
                crate::components::field(
                    ui,
                    t("Replace with"),
                    replacement,
                    crate::components::FieldOptions { mono: true, fill: true, ..Default::default() },
                );
                crate::components::checkbox(ui, t("Use regular expression"), regex);
                if *regex {
                    ui.label(egui::RichText::new(t("$1 refers to captured groups.")).small().weak());
                }
                let ready = !query.trim().is_empty();
                ui.label(egui::RichText::new(t("Only open files change now; saving writes them.")).small().weak());
                let (cancel, replace) = crate::components::dialog_footer(ui, t("Cancel"), t("Replace"), crate::components::Confirm::Primary, ready);
                if cancel.clicked() {
                    cancelled = true;
                }
                if replace.clicked() && ready {
                    result = Some(AppDialogResult::ReplaceProject(query.clone(), replacement.clone(), *regex));
                }
            }
            AppDialog::ReplaceMatches { query, replacement, regex, token, matches } => {
                ui.label(egui::RichText::new(t("Select the occurrences to replace. Unchecked matches stay unchanged.")).small().weak());
                egui::ScrollArea::vertical().id_salt("replace-matches-list").max_height(300.0).show(ui, |ui| {
                    for row in matches.iter_mut() {
                        let shown_text = row.text.replace('\n', " ");
                        let shown_replacement = row.replacement.replace('\n', " ");
                        let label = format!("{}:{} · {shown_text} → {shown_replacement}", row.file, row.line);
                        crate::components::checkbox(ui, &label, &mut row.selected);
                    }
                });
                let selected: Vec<u64> = matches.iter().filter(|row| row.selected).map(|row| row.id).collect();
                let ready = !selected.is_empty();
                let (cancel, replace) =
                    crate::components::dialog_footer(ui, t("Cancel"), t("Replace selected"), crate::components::Confirm::Primary, ready);
                if cancel.clicked() {
                    cancelled = true;
                }
                if replace.clicked() && ready {
                    result = Some(AppDialogResult::ReplaceSelected {
                        query: query.clone(),
                        replacement: replacement.clone(),
                        regex: *regex,
                        token: *token,
                        selected,
                    });
                }
            }
            AppDialog::Headings { file, headings, selected, title } => {
                ui.label(tf("Headings in {file}", &[("file", file)]));
                egui::ScrollArea::vertical().id_salt("heading-list").max_height(220.0).show(ui, |ui| {
                    for (index, heading) in headings.iter().enumerate() {
                        let label = format!("{}{}", "  ".repeat(usize::from(heading.level.saturating_sub(1))), heading.title);
                        let chosen = *selected == Some(index);
                        let row = crate::widgets::row(ui, crate::widgets::Row::new(&label).depth(usize::from(heading.level > 1)).selected(chosen));
                        let response = row.response.on_hover_text(tf("Line {line}", &[("line", &heading.line.to_string())]));
                        if response.clicked() {
                            *selected = Some(index);
                            title.clone_from(&heading.title);
                        }
                    }
                });
                if let Some(index) = *selected {
                    ui.label(t("Heading title"));
                    crate::components::field(
                        ui,
                        t("Heading title"),
                        title,
                        crate::components::FieldOptions { mono: true, fill: true, ..Default::default() },
                    );
                    let heading = &headings[index];
                    let ready = !title.trim().is_empty() && title != &heading.title;
                    let (cancel, rename) = crate::components::dialog_footer(ui, t("Cancel"), t("Rename"), crate::components::Confirm::Primary, ready);
                    if cancel.clicked() {
                        cancelled = true;
                    }
                    if rename.clicked() && ready {
                        result = Some(AppDialogResult::RenameHeading {
                            start: heading.start,
                            end: heading.end,
                            original: heading.title.clone(),
                            title: title.trim().to_owned(),
                        });
                    }
                } else {
                    ui.label(egui::RichText::new(t("Choose a heading to rename its title.")).small().weak());
                }
            }
            AppDialog::TableCells { stamp, undo_available, file, cells, formats, selected, text, scope, focus_cell, paste, paste_error } => {
                ui.label(tf("Table cells in {file}", &[("file", file)]));
                ui.label(egui::RichText::new(t("Table edits remain in the buffer until explicit Save.")).small().weak());
                if *undo_available && crate::components::button(ui, t("Undo table edit"), crate::components::Kind::Secondary).clicked() {
                    result = Some(AppDialogResult::UndoTableEdit(stamp.clone(), scope.clone()));
                }
                egui::ScrollArea::vertical().id_salt("table-cell-list").max_height(240.0).show(ui, |ui| {
                    for (index, cell) in cells.iter().enumerate() {
                        let label = tf(
                            "Table {table}, row {row}, column {column}: {text}",
                            &[
                                ("table", &cell.table.to_string()),
                                ("row", &cell.row.to_string()),
                                ("column", &cell.column.to_string()),
                                ("text", &cell.text),
                            ],
                        );
                        let chosen = *selected == Some(index);
                        if crate::widgets::row(ui, crate::widgets::Row::new(&label).selected(chosen)).response.clicked() {
                            *selected = Some(index);
                            text.clone_from(&cell.text);
                        }
                    }
                });
                if let Some(index) = *selected {
                    let cell = &cells[index];
                    let complex = formats.iter().find(|format| format.table == cell.table).is_some_and(|format| format.complex);
                    if complex {
                        ui.label(
                            egui::RichText::new(t("This table has merged cells (\\multicolumn or \\multirow); edit the source.")).small().weak(),
                        );
                    } else {
                        ui.label(t("Cell text"));
                        crate::components::field(
                            ui,
                            t("Cell text"),
                            text,
                            crate::components::FieldOptions { mono: true, fill: true, focus: std::mem::take(focus_cell), ..Default::default() },
                        );
                        if scope.is_none() {
                            ui.horizontal(|ui| {
                                if crate::components::button(ui, t("Insert row below"), crate::components::Kind::Secondary).clicked() {
                                    result = Some(AppDialogResult::TableEdit {
                                        stamp: stamp.clone(),
                                        target: cell.target(),
                                        operation: TableEditOperation::InsertRow,
                                        scope: None,
                                    });
                                }
                                if crate::components::button(ui, t("Delete row"), crate::components::Kind::Ghost).clicked() {
                                    result = Some(AppDialogResult::TableEdit {
                                        stamp: stamp.clone(),
                                        target: cell.target(),
                                        operation: TableEditOperation::DeleteRow,
                                        scope: None,
                                    });
                                }
                                if crate::components::button(ui, t("Insert column right"), crate::components::Kind::Secondary).clicked() {
                                    result = Some(AppDialogResult::TableEdit {
                                        stamp: stamp.clone(),
                                        target: cell.target(),
                                        operation: TableEditOperation::InsertColumn,
                                        scope: None,
                                    });
                                }
                                if crate::components::button(ui, t("Delete column"), crate::components::Kind::Ghost).clicked() {
                                    result = Some(AppDialogResult::TableEdit {
                                        stamp: stamp.clone(),
                                        target: cell.target(),
                                        operation: TableEditOperation::DeleteColumn,
                                        scope: None,
                                    });
                                }
                            });
                            ui.label(t("Paste CSV or TSV into the table"));
                            crate::components::multiline_field(ui, t("Paste CSV or TSV into the table"), paste, t("Paste rows and columns here"), 3);
                            if crate::components::button(ui, t("Paste into cells"), crate::components::Kind::Secondary).clicked() {
                                match crate::designers::parse_table(paste) {
                                    Ok(rows) if !rows.is_empty() => {
                                        *paste_error = None;
                                        result = Some(AppDialogResult::TableEdit {
                                            stamp: stamp.clone(),
                                            target: cell.target(),
                                            operation: TableEditOperation::Paste(rows),
                                            scope: None,
                                        });
                                    }
                                    Ok(_) => *paste_error = Some(t("Paste at least one row.").to_owned()),
                                    Err(error) => *paste_error = Some(error),
                                }
                            }
                            if let Some(error) = paste_error.as_ref() {
                                ui.label(egui::RichText::new(error.as_str()).small().color(crate::theme::error(ui)));
                            }
                            if let Some(format) = formats.iter().find(|format| format.table == cell.table) {
                                match &format.alignment {
                                    Some(spec) => {
                                        crate::components::section_title(ui, t("Column alignment"));
                                        for column in 0..format.columns {
                                            let current = spec.chars().nth(column).unwrap_or('l');
                                            let mut chosen = match current {
                                                'c' => 1,
                                                'r' => 2,
                                                _ => 0,
                                            };
                                            ui.horizontal(|ui| {
                                                ui.label(tf("Column {n}", &[("n", &(column + 1).to_string())]));
                                                let entries = [
                                                    Entry::new(0_u32, t("Left").to_owned()),
                                                    Entry::new(1_u32, t("Center").to_owned()),
                                                    Entry::new(2_u32, t("Right").to_owned()),
                                                ];
                                                crate::components::select(
                                                    ui,
                                                    &tf("Column {n} alignment", &[("n", &(column + 1).to_string())]),
                                                    &mut chosen,
                                                    &entries,
                                                );
                                            });
                                            let alignment = ["l", "c", "r"][chosen.min(2) as usize];
                                            if !alignment.starts_with(current) {
                                                result = Some(AppDialogResult::TableEdit {
                                                    stamp: stamp.clone(),
                                                    target: cell.target(),
                                                    operation: TableEditOperation::Alignment { column, alignment: alignment.to_owned() },
                                                    scope: None,
                                                });
                                            }
                                        }
                                        let mut booktabs = format.booktabs;
                                        if crate::components::checkbox(ui, t("Booktabs rules"), &mut booktabs) {
                                            result = Some(AppDialogResult::TableEdit {
                                                stamp: stamp.clone(),
                                                target: cell.target(),
                                                operation: TableEditOperation::Rules(booktabs),
                                                scope: None,
                                            });
                                        }
                                    }
                                    None => {
                                        ui.label(
                                            egui::RichText::new(t("This table's column spec is too complex to align here; edit the source."))
                                                .small()
                                                .weak(),
                                        );
                                    }
                                }
                            }
                        }
                        if result.is_none() {
                            let ready = text.trim() != cell.text && (scope.is_some() || !text.trim().is_empty());
                            let (cancel, set) =
                                crate::components::dialog_footer(ui, t("Cancel"), t("Apply"), crate::components::Confirm::Primary, ready);
                            if cancel.clicked() {
                                cancelled = true;
                            }
                            if set.clicked() && ready {
                                result = Some(AppDialogResult::TableEdit {
                                    stamp: stamp.clone(),
                                    target: cell.target(),
                                    operation: TableEditOperation::SetCell(text.trim().to_owned()),
                                    scope: scope.clone(),
                                });
                            }
                        }
                    }
                } else {
                    ui.label(egui::RichText::new(t("Choose a cell to edit its text.")).small().weak());
                }
            }
            AppDialog::VisualCaption { stamp, text, focus, undo_available } => {
                ui.label(egui::RichText::new(t("Caption edits remain in the buffer until explicit Save.")).small().weak());
                if *undo_available && crate::components::button(ui, t("Undo caption edit"), crate::components::Kind::Secondary).clicked() {
                    result = Some(AppDialogResult::UndoVisualCaption(stamp.clone()));
                }
                ui.label(t("Caption"));
                crate::components::field(
                    ui,
                    t("Caption"),
                    text,
                    crate::components::FieldOptions { fill: true, focus: std::mem::take(focus), ..Default::default() },
                );
                if result.is_none() {
                    let ready = !text.is_empty() && *text != stamp.scope().text;
                    let (cancel, apply) = crate::components::dialog_footer(ui, t("Cancel"), t("Apply"), crate::components::Confirm::Primary, ready);
                    if cancel.clicked() {
                        cancelled = true;
                    }
                    if apply.clicked() && ready {
                        // No trimming or normalization. The sealed pure plan
                        // encodes plain text and validates exact source bytes.
                        result = Some(AppDialogResult::VisualCaptionApply(stamp.clone(), text.clone()));
                    }
                }
            }
            AppDialog::VisualFormula { stamp, expression, draft_epoch, focus, undo_available } => {
                // Scope all real modal controls to a nonrecycled view.
                ui.push_id(("formula-modal-view", stamp.view_identity()), |ui| {
                    ui.label(egui::RichText::new(t("Edit one simple LaTeX expression. Source and preview wait for explicit Save.")).small().weak());
                    ui.label(t("Expression"));
                    let field = crate::components::field(
                        ui,
                        t("Expression"),
                        expression,
                        crate::components::FieldOptions { fill: true, focus: std::mem::take(focus), mono: true, ..Default::default() },
                    );
                    // Retire action identities on every real draft change,
                    // even A→B→A. Input identity stays stable. Exhaustion
                    // disables Apply/Undo instead of recycling authority.
                    if field.changed {
                        *draft_epoch = draft_epoch.and_then(|value| value.checked_add(1));
                    }
                    ui.push_id(("formula-draft", *draft_epoch), |ui| {
                        if draft_epoch.is_some()
                            && *undo_available
                            && crate::components::button(ui, t("Undo equation edit"), crate::components::Kind::Secondary).clicked()
                        {
                            result = Some(AppDialogResult::UndoVisualFormula(stamp.clone()));
                        }
                        let ready =
                            draft_epoch.is_some() && !expression.is_empty() && expression.len() <= 4096 && *expression != stamp.scope().expression;
                        let (cancel, apply) =
                            crate::components::dialog_footer(ui, t("Cancel"), t("Apply"), crate::components::Confirm::Primary, ready);
                        if cancel.clicked() {
                            cancelled = true;
                        }
                        if result.is_none() && apply.clicked() && ready {
                            result = Some(AppDialogResult::VisualFormulaApply(stamp.clone(), expression.clone()));
                        }
                    });
                });
            }
            AppDialog::VisualAsset { stamp, candidates, filter, selected, focus, undo_available } => {
                // Each re-opened selection view owns distinct actual controls;
                // row IDs also include their exact indexed spelling.
                ui.push_id(("asset-modal-view", stamp.view_identity()), |ui| {
                    let width = crate::theme::size::PDF_PANE.min(ui.available_width());
                    ui.set_min_width(width);
                    ui.set_max_width(width);
                    let current = &stamp.scope().path;
                    ui.add(egui::Label::new(tf("Current image: {path}", &[("path", current)])).truncate()).on_hover_text(current);
                    ui.label(egui::RichText::new(t("Choose an indexed image. The source changes only on Apply and remains unsaved.")).small().weak());
                    if *undo_available && crate::components::button(ui, t("Undo image change"), crate::components::Kind::Secondary).clicked() {
                        result = Some(AppDialogResult::UndoVisualAsset(stamp.clone()));
                    }
                    crate::components::field(
                        ui,
                        t("Filter indexed images"),
                        filter,
                        crate::components::FieldOptions { fill: true, focus: std::mem::take(focus), ..Default::default() },
                    );
                    // No user-entered path authority. Search is a bounded
                    // case-insensitive ASCII substring of the exact names.
                    let query = (filter.len() <= 1024).then(|| filter.to_ascii_lowercase());
                    let matches = |path: &str| query.as_ref().is_some_and(|query| path.to_ascii_lowercase().contains(query));
                    if result.is_none()
                        && let Some(token) = selected.as_ref().filter(|token| !matches(token.path()))
                    {
                        result = Some(AppDialogResult::VisualAssetClear(stamp.clone(), token.clone(), filter.clone()));
                    }
                    let filtered: Vec<_> = candidates.iter().filter(|path| matches(path)).collect();
                    if filtered.is_empty() {
                        ui.label(t("No compatible indexed images."));
                    } else {
                        let row = crate::theme::size::ROW;
                        let mut clicked = None;
                        let mut collision = false;
                        egui::ScrollArea::vertical().id_salt("indexed-image-list").max_height(row * 7.0).show_rows(
                            ui,
                            row,
                            filtered.len(),
                            |ui, range| {
                                ui.spacing_mut().item_spacing.y = 0.0;
                                for path in &filtered[range] {
                                    let chosen = selected.as_ref().is_some_and(|token| token.path() == path.as_str());
                                    let response = ui
                                        .push_id(("asset-choice", path), |ui| {
                                            crate::widgets::row(ui, crate::widgets::Row::new(path).selected(chosen)).response
                                        })
                                        .inner
                                        .on_hover_text(path.as_str());
                                    if response.clicked() {
                                        if clicked.is_some() {
                                            collision = true;
                                        }
                                        clicked = Some((*path).clone());
                                    }
                                }
                            },
                        );
                        if result.is_none()
                            && !collision
                            && let Some(path) = clicked
                        {
                            result = Some(AppDialogResult::VisualAssetSelect(stamp.clone(), path, filter.clone()));
                        }
                    }
                    if let Some(token) = selected.as_ref() {
                        ui.add(egui::Label::new(tf("Selected image: {path}", &[("path", token.path())])).truncate()).on_hover_text(token.path());
                    } else {
                        ui.label(t("Choose an image from the list."));
                    }
                    if result.is_none() {
                        let ready = selected.as_ref().is_some_and(|token| token.path() != current.as_str());
                        let (cancel, apply) =
                            crate::components::dialog_footer(ui, t("Cancel"), t("Apply"), crate::components::Confirm::Primary, ready);
                        if cancel.clicked() {
                            cancelled = true;
                        }
                        if apply.clicked()
                            && ready
                            && let Some(token) = selected
                        {
                            result = Some(AppDialogResult::VisualAssetApply(stamp.clone(), token.clone()));
                        }
                    }
                });
            }
            AppDialog::Snippets { list, name, body, selected, focus, dirty } => {
                egui::ScrollArea::vertical().id_salt("snippet-list").max_height(180.0).show(ui, |ui| {
                    for (index, snippet) in list.iter().enumerate() {
                        let chosen = *selected == Some(index);
                        if crate::widgets::row(ui, crate::widgets::Row::new(&snippet.name).selected(chosen)).response.clicked() {
                            *selected = Some(index);
                            name.clone_from(&snippet.name);
                            body.clone_from(&snippet.body);
                        }
                    }
                });
                ui.label(t("Name"));
                crate::components::field(
                    ui,
                    t("Name"),
                    name,
                    crate::components::FieldOptions { focus: std::mem::take(focus), fill: true, ..Default::default() },
                );
                ui.label(t("Snippet text"));
                crate::components::field(
                    ui,
                    t("Snippet text"),
                    body,
                    crate::components::FieldOptions { mono: true, fill: true, ..Default::default() },
                );
                ui.horizontal(|ui| {
                    let ready = !body.trim().is_empty();
                    if crate::components::button(ui, t("Save snippet"), crate::components::Kind::Secondary).clicked() && ready {
                        let snippet = crate::snippets_store::Snippet {
                            name: if name.trim().is_empty() { t("Snippet").to_owned() } else { name.trim().to_owned() },
                            body: body.trim().to_owned(),
                        };
                        match *selected {
                            Some(index) if index < list.len() => list[index] = snippet,
                            _ => list.push(snippet),
                        }
                        *dirty = true;
                        *selected = None;
                        name.clear();
                        body.clear();
                        *focus = true;
                    }
                    if crate::components::button(ui, t("Delete snippet"), crate::components::Kind::Ghost).clicked()
                        && let Some(index) = selected.take()
                        && index < list.len()
                    {
                        list.remove(index);
                        *dirty = true;
                        name.clear();
                        body.clear();
                    }
                });
                ui.label(egui::RichText::new(t("Use backslash n in the text for a new line.")).small().weak());
                let insert_ready = selected.is_some_and(|index| list.get(index).is_some());
                let (cancel, insert) =
                    crate::components::dialog_footer(ui, t("Cancel"), t("Insert"), crate::components::Confirm::Primary, insert_ready);
                if cancel.clicked() {
                    result = Some(AppDialogResult::Snippets(list.clone(), None));
                }
                if insert.clicked()
                    && let Some(snippet) = selected.and_then(|index| list.get(index))
                {
                    result = Some(AppDialogResult::Snippets(list.clone(), Some(snippet.body.clone())));
                }
            }
            AppDialog::TemplatePreview { texture } => {
                ui.label(t("First page of the compiled template."));
                let size = texture.size_vec2();
                let width = size.x.min(ui.available_width()).max(1.0);
                ui.image((texture.id(), egui::vec2(width, size.y * width / size.x.max(1.0))));
            }
            AppDialog::SemanticInfo { text } => {
                egui::ScrollArea::vertical().id_salt("semantic-info").max_height(200.0).show(ui, |ui| {
                    ui.add(egui::Label::new(egui::RichText::new(text.as_str()).monospace()).wrap());
                });
            }
            AppDialog::VersionedComments { managed } => {
                if let Some(command) = managed.body(ui) {
                    result = Some(AppDialogResult::VersionedCommentCommand(managed.generation, command, Box::new(managed.drafts())));
                }
            }
            AppDialog::ReviewImport { page } => {
                let (action, cancel) = page.body(ui);
                cancelled = cancel;
                if let Some(action) = action {
                    result = Some(AppDialogResult::ReviewImportAction(page.generation(), Box::new(action)));
                }
            }
            AppDialog::ReviewExport { page } => {
                let (action, cancel) = page.body(ui);
                cancelled = cancel;
                if let Some(action) = action {
                    result = Some(AppDialogResult::ReviewExportAction(page.generation(), Box::new(action)));
                }
            }
            AppDialog::ReviewUpgrade { generation, summary } => {
                ui.add(egui::Label::new(t("Upgrade only this project's local comments to stable identities. Existing decisions and duplicate comments are preserved; old anchors will need explicit re-anchor.")).wrap());
                ui.label(tf("{count} comments", &[("count", &summary.comments.to_string())]));
                ui.label(tf("{count} replies", &[("count", &summary.replies.to_string())]));
                ui.label(tf(
                    "Decisions: {pending} pending, {accepted} accepted, {rejected} rejected",
                    &[
                        ("pending", &summary.pending.to_string()),
                        ("accepted", &summary.accepted.to_string()),
                        ("rejected", &summary.rejected.to_string()),
                    ],
                ));
                ui.add(
                    egui::Label::new(t(if summary.backup_required {
                        "A verified exact backup of the original store will be kept. Older app versions cannot edit the upgraded store."
                    } else {
                        "No previous store exists to back up. Older app versions cannot edit the upgraded store."
                    }))
                    .wrap(),
                );
                let (cancel, confirm) = crate::components::dialog_footer(ui, t("Cancel"), t("Upgrade"), crate::components::Confirm::Primary, true);
                if cancel.clicked() {
                    cancelled = true;
                }
                if confirm.clicked() {
                    result = Some(AppDialogResult::ReviewUpgradeConfirm(*generation));
                }
            }
            AppDialog::ReviewChange { generation, before, after, source } => {
                egui::ScrollArea::vertical().id_salt("feedback-change-preview").max_height(300.0).show(ui, |ui| {
                    for (label, row) in [(t("Before"), before.as_ref()), (t("After"), after.as_ref())] {
                        ui.label(label);
                        ui.add(
                            egui::Label::new(format!("{} · {}–{}\n{}\n{}", row.file, row.start, row.end, row.quote, row.text))
                                .selectable(true)
                                .wrap(),
                        );
                        if let Some(proposal) = &row.suggestion {
                            ui.add(egui::Label::new(proposal).wrap());
                        }
                        for reply in &row.replies {
                            ui.add(egui::Label::new(&reply.text).wrap());
                        }
                    }
                    if let Some((digest, dirty)) = source {
                        ui.label(tf("Source fingerprint: {hash}", &[("hash", digest)]));
                        if *dirty {
                            ui.label(t("Unsaved source sample"));
                        }
                    }
                });
                ui.add(egui::Label::new(t("This changes feedback metadata only; source is not saved or edited.")).wrap());
                let (cancel, confirm) = crate::components::dialog_footer(ui, t("Cancel"), t("Confirm"), crate::components::Confirm::Primary, true);
                if cancel.clicked() {
                    cancelled = true;
                }
                if confirm.clicked() {
                    result = Some(AppDialogResult::ReviewChangeConfirm(*generation));
                }
            }
            AppDialog::FeedbackCopy { text } => {
                ui.add(
                    egui::Label::new(t(
                        "This attempted feedback change could not be verified. Copy the draft if needed, then reopen Review; do not retry blindly.",
                    ))
                    .wrap(),
                );
                egui::ScrollArea::vertical().id_salt("feedback-copy").max_height(280.0).show(ui, |ui| {
                    ui.add(egui::Label::new(text.as_str()).selectable(true).wrap());
                });
                if crate::components::button(ui, t("Copy"), crate::components::Kind::Secondary).clicked() {
                    ui.ctx().copy_text(text.clone());
                }
            }
            AppDialog::ReviewReconcileV2 { generation, accepted, record } => {
                ui.add(
                    egui::Label::new(format!("{} · {}\n{}\n{}", record.file, record.text, record.quote, record.suggestion.as_deref().unwrap_or("")))
                        .selectable(true)
                        .wrap(),
                );
                ui.add(
                    egui::Label::new(t(if *accepted {
                        "After inspecting the saved source, mark this proposal accepted? This does not edit source."
                    } else {
                        "Reopen this proposal? This does not undo source changes."
                    }))
                    .wrap(),
                );
                let (cancel, confirm) = crate::components::dialog_footer(ui, t("Cancel"), t("Confirm"), crate::components::Confirm::Primary, true);
                if cancel.clicked() {
                    cancelled = true;
                }
                if confirm.clicked() {
                    result = Some(AppDialogResult::ReviewReconcileConfirm(*generation));
                }
            }
            AppDialog::Comments { scope, list, stale, selected, text, reply, reply_to, suggestion, anchor, focus, dirty, copy_only } => {
                if *copy_only {
                    ui.add(
                        egui::Label::new(t(
                            "Stored comments changed. This copy is read-only; copy its JSON if needed, then close and reopen Comments.",
                        ))
                        .wrap(),
                    );
                }
                egui::ScrollArea::vertical().id_salt("comment-list").max_height(200.0).show(ui, |ui| {
                    for (index, comment) in list.iter().enumerate() {
                        let mut label = comment.text.clone();
                        if comment.resolved {
                            label.push_str(&format!(" ({})", t("resolved")));
                        }
                        if stale.get(index).copied().unwrap_or(false) {
                            label.push_str(&format!(" ({})", t("anchor needs checking")));
                        }
                        if !comment.replies.is_empty() {
                            label.push_str(&format!(" · {}", tf("{count} replies", &[("count", &comment.replies.len().to_string())])));
                        }
                        if comment.suggestion.is_some() {
                            label.push_str(&format!(" · {}", t("suggestion")));
                        }
                        let chosen = *selected == Some(index);
                        let row = crate::widgets::row(ui, crate::widgets::Row::new(&label).selected(chosen));
                        let row = row.response.on_hover_text(format!("{} · {}", comment.file, comment.quote));
                        if row.clicked() {
                            *selected = Some(index);
                            *reply_to = None;
                            suggestion.clone_from(&comment.suggestion.clone().unwrap_or_default());
                        }
                    }
                });
                if *copy_only {
                    if let Some(comment) = selected.and_then(|index| list.get(index)) {
                        ui.label(t("Quoted text"));
                        ui.add(egui::Label::new(comment.quote.as_str()).selectable(true).wrap());
                        if let Some(replacement) = &comment.suggestion {
                            ui.label(t("Diff"));
                            ui.add(egui::Label::new(suggestion_diff(&comment.quote, replacement)).selectable(true).wrap());
                        }
                    }
                    if crate::components::button(ui, t("Copy comments JSON"), crate::components::Kind::Secondary).clicked()
                        && let Ok(json) = serde_json::to_string_pretty(list)
                    {
                        ui.ctx().copy_text(json);
                    }
                    return (result, cancelled);
                }
                if let Some(index) = *selected
                    && index < list.len()
                    && list[index].decision.is_none()
                {
                    ui.horizontal(|ui| {
                        let toggle = if list[index].resolved { "Reopen" } else { "Resolve" };
                        if crate::components::button(ui, t(toggle), crate::components::Kind::Secondary).clicked() {
                            list[index].resolved = !list[index].resolved;
                            *dirty = true;
                        }
                        if crate::components::button(ui, t("Delete comment"), crate::components::Kind::Ghost).clicked() {
                            list.remove(index);
                            if index < stale.len() {
                                stale.remove(index);
                            }
                            *selected = None;
                            *reply_to = None;
                            *dirty = true;
                        }
                        if crate::components::button(ui, t("Go to comment"), crate::components::Kind::Ghost).clicked()
                            && *selected == Some(index)
                            && let Some(comment) = list.get(index)
                        {
                            result = Some(AppDialogResult::CommentJump(comment.clone(), list.clone(), scope.clone()));
                        }
                    });
                }
                // Delete may have removed the selected (including the last) comment above.
                if let Some(index) = *selected
                    && index < list.len()
                    && list[index].decision.is_none()
                {
                    if !list[index].replies.is_empty() {
                        ui.label(t("Replies"));
                        for (reply_index, entry) in list[index].replies.iter().enumerate() {
                            let depth = crate::comments_store::reply_depth(&list[index].replies, reply_index);
                            ui.horizontal(|ui| {
                                ui.add_space(depth.min(6) as f32 * 12.0);
                                ui.label(egui::RichText::new(entry.text.as_str()).small());
                                if crate::components::button_with(
                                    ui,
                                    t("Reply"),
                                    crate::components::Kind::Ghost,
                                    None,
                                    crate::components::Density::Compact,
                                    true,
                                )
                                .clicked()
                                {
                                    *reply_to = Some(reply_index);
                                }
                            });
                        }
                    }
                    if let Some(parent) = *reply_to
                        && let Some(entry) = list[index].replies.get(parent)
                    {
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(tf("Replying to: {text}", &[("text", &entry.text)])).small().weak());
                            if crate::components::button(ui, t("Cancel reply"), crate::components::Kind::Ghost).clicked() {
                                *reply_to = None;
                            }
                        });
                    }
                    ui.label(t("Reply"));
                    ui.horizontal(|ui| {
                        crate::components::field(ui, t("Reply"), reply, crate::components::FieldOptions { fill: true, ..Default::default() });
                        if crate::components::button(ui, t("Reply"), crate::components::Kind::Secondary).clicked() && !reply.trim().is_empty() {
                            let parent = reply_to.filter(|parent| *parent < list[index].replies.len());
                            list[index].replies.push(crate::comments_store::Reply { text: reply.trim().to_owned(), parent });
                            *dirty = true;
                            reply.clear();
                            *reply_to = None;
                        }
                    });
                    ui.label(t("Suggestion"));
                    crate::components::field(
                        ui,
                        t("Suggestion"),
                        suggestion,
                        crate::components::FieldOptions { mono: true, fill: true, ..Default::default() },
                    );
                    if let Some(current) = &list[index].suggestion {
                        ui.label(crate::fonts::semibold(t("Diff")).strong());
                        egui::ScrollArea::vertical().id_salt("comment-suggestion-diff").max_height(120.0).show(ui, |ui| {
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(suggestion_diff(&list[index].quote, current)).text_style(crate::fonts::code_small()),
                                )
                                .selectable(true)
                                .wrap(),
                            );
                        });
                    }
                    ui.horizontal(|ui| {
                        if crate::components::button(ui, t("Save suggestion"), crate::components::Kind::Secondary).clicked() {
                            let value = suggestion.trim();
                            list[index].suggestion = (!value.is_empty()).then(|| value.to_owned());
                            *dirty = true;
                        }
                        if list[index].suggestion.is_some() {
                            if crate::components::button_with(
                                ui,
                                t("Apply suggestion"),
                                crate::components::Kind::Primary,
                                None,
                                crate::components::Density::Regular,
                                !stale.get(index).copied().unwrap_or(true)
                                    && !*dirty
                                    && reply.trim().is_empty()
                                    && text.trim().is_empty()
                                    && suggestion.trim() == list[index].suggestion.as_deref().unwrap_or("").trim(),
                            )
                            .clicked()
                            {
                                result = Some(AppDialogResult::CommentApplySuggestion(list.clone(), index, scope.clone()));
                            }
                            if crate::components::button_with(
                                ui,
                                t("Reject suggestion"),
                                crate::components::Kind::Ghost,
                                None,
                                crate::components::Density::Regular,
                                !*dirty
                                    && !list[index].resolved
                                    && reply.trim().is_empty()
                                    && text.trim().is_empty()
                                    && suggestion.trim() == list[index].suggestion.as_deref().unwrap_or("").trim(),
                            )
                            .clicked()
                            {
                                result = Some(AppDialogResult::CommentRejectSuggestion(list.clone(), index, scope.clone()));
                            }
                        }
                    });
                    if list[index].suggestion.is_some()
                        && (*dirty
                            || !reply.trim().is_empty()
                            || !text.trim().is_empty()
                            || suggestion.trim() != list[index].suggestion.as_deref().unwrap_or("").trim())
                    {
                        ui.add(egui::Label::new(t("Save and reopen comments before applying a suggestion.")).wrap());
                    }
                }
                if let Some(comment) = selected.and_then(|index| list.get(index))
                    && comment.decision.is_some()
                {
                    ui.add(egui::Label::new(t("Manage pending or recorded decisions in the Review sidebar.")).wrap());
                    ui.label(t("Quoted text"));
                    ui.add(egui::Label::new(comment.quote.as_str()).selectable(true).wrap());
                    if let Some(replacement) = &comment.suggestion {
                        ui.label(t("Diff"));
                        ui.add(egui::Label::new(suggestion_diff(&comment.quote, replacement)).selectable(true).wrap());
                    }
                }
                if let Some((file, start, end, quote)) = anchor.clone() {
                    ui.label(tf("Comment on “{quote}” in {file}", &[("quote", &quote), ("file", &file)]));
                    ui.label(t("New comment"));
                    crate::components::field(
                        ui,
                        t("New comment"),
                        text,
                        crate::components::FieldOptions { focus: std::mem::take(focus), fill: true, ..Default::default() },
                    );
                    let ready = !text.trim().is_empty();
                    if crate::components::button(ui, t("Add comment"), crate::components::Kind::Primary).clicked() && ready {
                        list.push(crate::comments_store::Comment {
                            file,
                            start,
                            end,
                            quote,
                            text: text.trim().to_owned(),
                            resolved: false,
                            replies: Vec::new(),
                            suggestion: None,
                            decision: None,
                        });
                        stale.push(false);
                        *dirty = true;
                        text.clear();
                        *anchor = None;
                    }
                } else {
                    ui.label(egui::RichText::new(t("Select text in the editor to add a comment.")).small().weak());
                }
                if crate::components::button_with(
                    ui,
                    t("Upgrade local feedback…"),
                    crate::components::Kind::Secondary,
                    None,
                    crate::components::Density::Regular,
                    !*dirty
                        && text.trim().is_empty()
                        && reply.trim().is_empty()
                        && scope.is_some()
                        && selected
                            .and_then(|index| list.get(index))
                            .is_none_or(|row| suggestion.trim() == row.suggestion.as_deref().unwrap_or("").trim()),
                )
                .clicked()
                {
                    result = Some(AppDialogResult::CommentUpgrade(list.clone(), scope.clone()));
                }
                ui.horizontal(|ui| {
                    if crate::components::button(ui, t("Export comments…"), crate::components::Kind::Secondary).clicked() {
                        result = Some(AppDialogResult::CommentExport(list.clone(), scope.clone()));
                    }
                    if crate::components::button(ui, t("Import comments…"), crate::components::Kind::Secondary).clicked() {
                        result = Some(AppDialogResult::CommentImport(list.clone(), scope.clone()));
                    }
                });
            }
            AppDialog::WordCount { stats } => {
                let caption = if stats.literal_latex {
                    tf("In {file}; source estimate, no macro expansion.", &[("file", &stats.file)])
                } else if stats.literal_typst {
                    tf("In {file}; literal source estimate, no code evaluation.", &[("file", &stats.file)])
                } else {
                    tf("In {file}; comments and commands are not counted.", &[("file", &stats.file)])
                };
                ui.label(egui::RichText::new(caption).small().weak());
                ui.add_space(crate::theme::spacing::SM);
                egui::Grid::new("word-count-grid").num_columns(2).spacing([32.0, 6.0]).show(ui, |ui| {
                    for (label, value) in [
                        ("Total words", stats.words),
                        ("Headers", stats.headers),
                        ("Math inline", stats.math_inline),
                        ("Math display", stats.math_display),
                        ("Characters", stats.characters),
                        ("Characters (no spaces)", stats.characters_no_spaces),
                        ("Non-empty lines", stats.lines),
                    ] {
                        ui.label(t(label));
                        ui.label(egui::RichText::new(value.to_string()).strong());
                        ui.end_row();
                    }
                });
                if stats.literal_latex || stats.literal_typst {
                    ui.add_space(crate::theme::spacing::SM);
                    ui.horizontal(|ui| {
                        if stats.project_available
                            && crate::components::button(ui, t("Project sources…"), crate::components::Kind::Secondary).clicked()
                        {
                            result = Some(AppDialogResult::OpenProjectWordCount);
                        }
                        if crate::components::button(ui, t("Sections…"), crate::components::Kind::Secondary).clicked() {
                            result = Some(AppDialogResult::OpenSectionWordCount);
                        }
                    });
                } else if stats.project_available {
                    ui.add_space(crate::theme::spacing::SM);
                    if crate::components::button(ui, t("Project sources…"), crate::components::Kind::Secondary).clicked() {
                        result = Some(AppDialogResult::OpenProjectWordCount);
                    }
                }
            }
            AppDialog::ProjectWordCount { report } => {
                use pho_typeset_engine::ProjectWordCountReason as Reason;
                let typst = pho_typeset_project::FileKind::from_path(std::path::Path::new(&report.main)) == pho_typeset_project::FileKind::Typst;
                let reason_label = |reason| match reason {
                    Reason::Repeated => t("Repeated include"),
                    Reason::Cycle => t("Include cycle"),
                    Reason::Missing => t("Missing source"),
                    Reason::Ambiguous => t("Ambiguous source"),
                    Reason::OutsideRoot => t("Outside project"),
                    Reason::Unsupported => t("Unsupported include"),
                    Reason::NotSource if typst => t("Not a Typst source"),
                    Reason::NotSource => t("Not a LaTeX source"),
                    Reason::Unavailable => t("Source unavailable"),
                    Reason::Limit => t("Count limit reached"),
                };
                ui.set_width(ui.ctx().content_rect().width().min(560.0) * 0.88);
                ui.label(egui::RichText::new(tf("Main: {file}", &[("file", &report.main)])).strong());
                ui.label(
                    egui::RichText::new(if typst {
                        t("Literal Typst source estimate; each directly included file counted once. Imports and evaluated code are not followed.")
                    } else {
                        t("Literal LaTeX source estimate; each reachable file counted once. No macro or conditional evaluation.")
                    })
                    .small()
                    .weak(),
                );
                egui::ScrollArea::vertical()
                    .id_salt("project-count-results")
                    .max_height((ui.ctx().content_rect().height() * 0.48).clamp(140.0, 470.0))
                    .show(ui, |ui| {
                        let totals = &report.totals;
                        egui::Grid::new("project-count-totals").num_columns(2).spacing([32.0, 6.0]).show(ui, |ui| {
                            for (label, value) in [
                                ("Total words", totals.words),
                                ("Headers", totals.headers),
                                ("Math inline", totals.math_inline),
                                ("Math display", totals.math_display),
                                ("Characters", totals.characters),
                                ("Characters (no spaces)", totals.characters_no_spaces),
                                ("Non-empty lines", totals.paragraphs),
                                ("Files counted", report.files.len() as u64),
                            ] {
                                ui.label(t(label));
                                ui.label(egui::RichText::new(value.to_string()).strong());
                                ui.end_row();
                            }
                        });
                        ui.add_space(crate::theme::spacing::SM);
                        ui.label(egui::RichText::new(t("Source files counted")).strong());
                        for row in &report.files {
                            ui.label(tf(
                                "{file}: {words} words, {headers} headers",
                                &[("file", &row.file), ("words", &row.counts.words.to_string()), ("headers", &row.counts.headers.to_string())],
                            ));
                        }
                        ui.add_space(crate::theme::spacing::SM);
                        ui.label(tf(
                            "{repeated} repeated, {cycles} cycles, {omitted} omission notices",
                            &[
                                ("repeated", &report.repeated.to_string()),
                                ("cycles", &report.cycles.to_string()),
                                ("omitted", &report.omitted.to_string()),
                            ],
                        ));
                        if report.limited {
                            ui.label(egui::RichText::new(t("Partial count: a processing limit was reached.")).strong());
                        }
                        for notice in &report.notices {
                            let location = if notice.line == 0 { notice.source.clone() } else { format!("{}:{}", notice.source, notice.line) };
                            ui.label(format!(
                                "{location} — {}{}",
                                reason_label(notice.reason),
                                notice.path.as_ref().map(|path| format!(" ({path})")).unwrap_or_default()
                            ));
                        }
                        if report.notices_total > report.notices.len() as u64 {
                            ui.label(tf(
                                "{count} additional notices not listed",
                                &[("count", &(report.notices_total - report.notices.len() as u64).to_string())],
                            ));
                        }
                        ui.label(
                            egui::RichText::new(t("Limits: 256 source files, 16 MiB, 4096 include records; up to 128 notice details."))
                                .small()
                                .weak(),
                        );
                    });
                ui.add_space(crate::theme::spacing::SM);
                if crate::components::button(ui, t("Back to file count"), crate::components::Kind::Secondary).clicked() {
                    result = Some(AppDialogResult::OpenFileWordCount);
                }
            }
            AppDialog::SectionWordCount { report } => {
                use pho_typeset_engine::{SectionSourceCounts, SectionSourceKind};
                let metrics = |counts: &SectionSourceCounts| {
                    tf(
                        "{words} words, {headers} headers, {inline} inline math, {display} display math",
                        &[
                            ("words", &counts.words.to_string()),
                            ("headers", &counts.headers.to_string()),
                            ("inline", &counts.math_inline.to_string()),
                            ("display", &counts.math_display.to_string()),
                        ],
                    )
                };
                ui.set_width(ui.ctx().content_rect().width().min(560.0) * 0.88);
                let caption = if pho_typeset_project::FileKind::from_path(std::path::Path::new(&report.file)) == pho_typeset_project::FileKind::Typst
                {
                    tf(
                        "In {file}; flat literal sections, heading words included; no code evaluation or cross-file expansion.",
                        &[("file", &report.file)],
                    )
                } else {
                    tf("In {file}; flat literal sections, heading words included; no macro or cross-file expansion.", &[("file", &report.file)])
                };
                ui.label(egui::RichText::new(caption).small().weak());
                ui.label(egui::RichText::new(t("Total source count")).strong());
                ui.label(metrics(&report.totals));
                egui::ScrollArea::vertical()
                    .id_salt("section-source-count")
                    .max_height((ui.ctx().content_rect().height() * 0.48).clamp(140.0, 470.0))
                    .show(ui, |ui| {
                        for row in &report.sections {
                            ui.add_space(crate::theme::spacing::SM);
                            let title = match row.kind {
                                SectionSourceKind::BeforeFirstHeading => t("Before first heading").to_owned(),
                                SectionSourceKind::RemainingHeadings => {
                                    tf("Remaining {count} headings", &[("count", &report.additional_sections.to_string())])
                                }
                                SectionSourceKind::Heading => {
                                    let literal = row.title.as_deref().unwrap_or_default();
                                    let title = if row.title_truncated { format!("{literal}…") } else { literal.to_owned() };
                                    if let Some(level) = row.level {
                                        tf("Level {level}: {title}", &[("level", &level.to_string()), ("title", &title)])
                                    } else {
                                        tf("Heading: {title}", &[("title", &title)])
                                    }
                                }
                            };
                            ui.label(egui::RichText::new(title).strong());
                            if row.start_byte == row.end_byte {
                                ui.label(egui::RichText::new(t("Empty source range")).small().weak());
                            } else {
                                ui.label(
                                    egui::RichText::new(tf(
                                        "Lines {start}–{end}",
                                        &[("start", &row.start_line.to_string()), ("end", &row.end_line.to_string())],
                                    ))
                                    .small()
                                    .weak(),
                                );
                            }
                            ui.label(metrics(&row.counts));
                        }
                        ui.add_space(crate::theme::spacing::SM);
                        ui.label(
                            egui::RichText::new(tf(
                                "Up to {rows} heading details; titles shortened to {chars} characters. Remaining headings are aggregated.",
                                &[("rows", &report.section_detail_limit.to_string()), ("chars", &report.title_character_limit.to_string())],
                            ))
                            .small()
                            .weak(),
                        );
                    });
                ui.add_space(crate::theme::spacing::SM);
                if crate::components::button(ui, t("Back to file count"), crate::components::Kind::Secondary).clicked() {
                    result = Some(AppDialogResult::OpenFileWordCountFromSections);
                }
            }
            AppDialog::About => {
                let fill = crate::theme::tokens(ui).dialog;
                crate::components::wordmark(ui, crate::theme::size::ABOUT_MARK, fill);
                ui.add_space(crate::theme::spacing::SM);
                ui.label(t("A local-first LaTeX authoring environment for researchers, students and engineers."));
                ui.add_space(crate::theme::spacing::SM);
                ui.label(t("Status: prototype."));
                ui.label(t("Compilation uses the TeX distribution installed on this machine. Nothing from TeX Live, MiKTeX or MacTeX is bundled."));
                ui.label(t("PDF preview uses the shared craft-pdf / hayro stack."));
                ui.add_space(crate::theme::spacing::SM);
                ui.label(t("Not yet: collaboration, shared cloud history and WASM. The local MCP server is available from Help → MCP server."));
                ui.add_space(crate::theme::spacing::SM);
                ui.label(t("License: MIT OR Apache-2.0 (application code)."));
            }
            AppDialog::Shortcuts => {
                egui::Grid::new("shortcut-grid").num_columns(2).striped(true).show(ui, |ui| {
                    for (keys, action) in SHORTCUT_ROWS {
                        ui.label(egui::RichText::new(keys).monospace());
                        ui.label(t(action));
                        ui.end_row();
                    }
                });
            }
        }
        (result, cancelled)
    }
}

/// The sections of the Settings dialog, in the order of its left column.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum SettingsTab {
    #[default]
    Editor,
    Spelling,
    Compiler,
    Appearance,
    Ai,
    ReferenceLibrary,
}

impl SettingsTab {
    const ALL: [Self; 6] = [Self::Editor, Self::Spelling, Self::Compiler, Self::Appearance, Self::Ai, Self::ReferenceLibrary];

    fn label(self) -> &'static str {
        match self {
            Self::Editor => "Editor",
            Self::Spelling => "Spelling and language",
            Self::Compiler => "Compiler",
            Self::Appearance => "Appearance",
            Self::Ai => "AI",
            Self::ReferenceLibrary => "Local reference library",
        }
    }

    fn icon(self) -> &'static str {
        match self {
            Self::Editor => crate::icons::CODE,
            Self::Spelling => crate::icons::CHECK,
            Self::Compiler => crate::icons::BUILD,
            Self::Appearance => crate::icons::CONTRAST,
            Self::Ai => crate::icons::INFO,
            Self::ReferenceLibrary => crate::icons::BOOK,
        }
    }
}

/// A copy of the user's preferences that the Settings dialog edits; Save hands it back to the app.
#[derive(Clone)]
pub(crate) struct Preferences {
    pub tab: SettingsTab,
    pub autosave: bool,
    pub line_wrap: bool,
    pub equation_preview: bool,
    pub font_size: f32,
    pub auto_compile: bool,
    pub halt_on_error: bool,
    pub draft: bool,
    pub engine: Option<pho_typeset_project::Engine>,
    pub typst: bool,
    pub spell_language: Option<String>,
    pub spell_languages: Vec<String>,
    /// What "Default" means: aspell's own language, when it said.
    pub spell_default: Option<String>,
    /// What "Project default" means: the engine pho-typeset.toml names, else Latexmk.
    pub project_engine: pho_typeset_project::Engine,
    pub theme: crate::settings::ThemeChoice,
    pub language: String,
    pub languages: Vec<(String, String)>,
    pub ai: Option<AiSettings>,
}

/// One on/off preference: a switch with its title, and a muted description under the title.
fn toggle_row(ui: &mut Ui, value: &mut bool, title: &str, description: &str, enabled: bool) {
    // Laid out as every other settings row: title and description on the left, the switch at the
    // end edge of the control column (where the selects end), so all rows of a page share one rhythm and one edge.
    ui.add_enabled_ui(enabled, |ui| {
        field_row(ui, title, description, |ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                crate::components::switch_named(ui, title, value);
            });
        });
    });
}

/// A labelled row whose control the caller draws on the right.
fn field_row(ui: &mut Ui, title: &str, description: &str, control: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.set_width((ui.available_width() - 200.0).max(120.0));
            ui.label(egui::RichText::new(title).strong());
            ui.add(egui::Label::new(egui::RichText::new(description).small().weak()).wrap());
        });
        // The control column has one fixed width and a justified layout: a kit control sized
        // `FillWidth` takes the whole column only there (in a horizontal row it keeps its own
        // width), so selects and fields in a page share both edges.
        let width = ui.available_width();
        ui.allocate_ui_with_layout(egui::vec2(width, crate::theme::size::CONTROL), egui::Layout::top_down_justified(egui::Align::Min), |ui| {
            ui.set_width(width);
            control(ui);
        });
    });
    ui.add_space(crate::theme::spacing::SM);
}

fn settings_page(ui: &mut Ui, prefs: &mut Preferences) -> Option<AppDialogResult> {
    use pho_typeset_project::Engine;
    match prefs.tab {
        SettingsTab::Editor => {
            toggle_row(ui, &mut prefs.autosave, t("Autosave"), t("Save edited files after a short pause"), true);
            toggle_row(ui, &mut prefs.line_wrap, t("Line wrapping"), t("Wrap long source lines to the editor width"), true);
            toggle_row(
                ui,
                &mut prefs.equation_preview,
                t("Equation preview"),
                t("Show the formula under the cursor, typeset by your TeX install once you approve compiling"),
                true,
            );
            field_row(ui, t("Editor font size"), t("Size of the source text, in points"), |ui| {
                // Whole points only, so a list reads "13 pt" where a slider showed "13.0 pt".
                let sizes: Vec<Entry<f32>> = (10..=22).map(|size| Entry::new(size as f32, format!("{size} pt"))).collect();
                prefs.font_size = prefs.font_size.round();
                crate::components::select_with(ui, t("Editor font size"), &mut prefs.font_size, &sizes, true);
            });
        }
        SettingsTab::Spelling => {
            field_row(ui, t("Spellcheck language"), t("Dictionary used by Check Spelling; it comes from the local aspell"), |ui| {
                let default = match &prefs.spell_default {
                    Some(language) => tf("Default ({language})", &[("language", language)]),
                    None => t("Default").to_owned(),
                };
                let mut languages = vec![Entry::new(None, default)];
                languages.extend(prefs.spell_languages.iter().map(|language| Entry::new(Some(language.clone()), language.clone())));
                crate::components::select_with(ui, t("Spellcheck language"), &mut prefs.spell_language, &languages, true);
            });
            if prefs.spell_languages.is_empty() {
                ui.label(egui::RichText::new(t("No aspell dictionaries were found on this computer.")).small().weak());
            }
        }
        SettingsTab::Compiler => {
            if prefs.typst {
                field_row(ui, t("Compiler"), t("Typst projects always compile with the typst command"), |ui| {
                    ui.label(t("Typst"));
                });
            } else {
                field_row(ui, t("Compiler"), t("LaTeX engine for this window; Project default follows pho-typeset.toml"), |ui| {
                    let engine_name = crate::i18n::t(prefs.project_engine.label());
                    let default = tf("Project default ({engine})", &[("engine", engine_name.trim_end_matches(" (recommended)"))]);
                    let mut engines = vec![Entry::new(None, default)];
                    engines.extend(
                        Engine::ALL
                            .into_iter()
                            .filter(|engine| *engine != Engine::Typst)
                            .map(|engine| Entry::new(Some(engine), crate::i18n::t(engine.label()))),
                    );
                    crate::components::select_with(ui, t("Compiler"), &mut prefs.engine, &engines, true);
                });
            }
            toggle_row(ui, &mut prefs.auto_compile, t("Auto compile"), t("Compile after each save, including autosave"), true);
            let latex = !prefs.typst;
            let draft_ok = latex && prefs.engine.is_none_or(pho_typeset_build::BuildOptions::draft_supported);
            toggle_row(
                ui,
                &mut prefs.draft,
                t("Draft mode (skip images)"),
                t("Draw frames instead of images to compile faster; latexmk only"),
                draft_ok,
            );
            toggle_row(
                ui,
                &mut prefs.halt_on_error,
                t("Stop on first error"),
                t("Stop TeX at the first error instead of trying to finish the PDF"),
                latex,
            );
            ui.add(
                egui::Label::new(
                    egui::RichText::new(t("External compiles start fresh. Leftover staging is kept; there is no verified reusable cache to clear."))
                        .small()
                        .weak(),
                )
                .selectable(false)
                .sense(egui::Sense::hover())
                .wrap(),
            );
        }
        SettingsTab::Appearance => {
            field_row(ui, t("Theme"), t("Light, dark, or follow the system"), |ui| {
                use crate::settings::ThemeChoice;
                let label = |choice: ThemeChoice| match choice {
                    ThemeChoice::System => t("System"),
                    ThemeChoice::Light => t("Light"),
                    ThemeChoice::Dark => t("Dark"),
                };
                let themes: Vec<Entry<ThemeChoice>> = [ThemeChoice::System, ThemeChoice::Light, ThemeChoice::Dark]
                    .into_iter()
                    .map(|choice| Entry::new(choice, label(choice)))
                    .collect();
                crate::components::select_with(ui, t("Theme"), &mut prefs.theme, &themes, true);
            });
            field_row(ui, t("Interface language"), t("Menus and messages; missing translations show in English"), |ui| {
                let languages: Vec<Entry<String>> = prefs.languages.iter().map(|(code, name)| Entry::new(code.clone(), name.clone())).collect();
                crate::components::select_with(ui, t("Interface language"), &mut prefs.language, &languages, true);
            });
        }
        SettingsTab::ReferenceLibrary => {
            ui.label(t("Choose a machine-local .bib library separately from project bibliography settings."));
            ui.label(egui::RichText::new(t("Remembered locations are not opened automatically.")).weak());
            if crate::components::button(ui, t("Open local reference library…"), crate::components::Kind::Secondary).clicked() {
                return Some(AppDialogResult::OpenReferenceSettings(Box::new(prefs.clone())));
            }
        }
        SettingsTab::Ai => match &mut prefs.ai {
            Some(settings) => return ai_fields(ui, settings),
            None => {
                ui.label(egui::RichText::new(t("AI settings are unavailable.")).weak());
            }
        },
    }
    None
}

/// Provider, model, base URL and key status, as rows like the other Settings tabs.
fn ai_fields(ui: &mut Ui, settings: &mut AiSettings) -> Option<AppDialogResult> {
    field_row(ui, t("Provider"), t("Requests go only to this provider, after a preview and your Send"), |ui| {
        let providers: Vec<Entry<String>> =
            settings.providers.iter().map(|provider| Entry::new(provider.id.clone(), provider.label.clone())).collect();
        if crate::components::select_with(ui, t("Provider"), &mut settings.provider, &providers, true)
            && let Some(provider) = settings.providers.iter().find(|provider| provider.id == settings.provider)
        {
            settings.model = provider.default_model.clone();
            settings.base_url = provider.default_base.clone();
        }
    });
    field_row(ui, t("Model"), t("The model name the provider expects"), |ui| {
        crate::components::field(
            ui,
            t("Model"),
            &mut settings.model,
            crate::components::FieldOptions { mono: true, fill: true, ..Default::default() },
        );
    });
    if settings.provider == "compatible" {
        field_row(ui, t("Base URL"), t("Ends in /v1, for example http://localhost:11434/v1; plain http only for localhost"), |ui| {
            crate::components::field(
                ui,
                t("Base URL"),
                &mut settings.base_url,
                crate::components::FieldOptions { mono: true, fill: true, ..Default::default() },
            );
        });
    }
    let mut action = None;
    if let Some(provider) = settings.providers.iter().find(|provider| provider.id == settings.provider) {
        let env = provider.key_env.clone().unwrap_or_else(|| t("the provider's key").to_owned());
        let (status, ok) = if provider.key_env_set && provider.key_stored {
            (tf("Key available from {env} and stored in the system keychain.", &[("env", &env)]), true)
        } else if provider.key_stored {
            (t("Key stored in the system keychain.").to_owned(), true)
        } else if provider.key_env_set {
            (tf("Key available from {env}.", &[("env", &env)]), true)
        } else if provider.requires_key {
            (tf("No key found. Set {env} in the environment before sending a request.", &[("env", &env)]), false)
        } else {
            (tf("No key required. Set {env} if this endpoint needs one.", &[("env", &env)]), true)
        };
        let tokens = crate::theme::tokens(ui);
        // The key's status is a sentence, not a control: it reads full width under the row, left
        // aligned, rather than squeezed into the control column.
        ui.label(egui::RichText::new(t("API key")).strong());
        ui.add(egui::Label::new(egui::RichText::new(t("Read from the environment or the system keychain; never logged")).small().weak()).wrap());
        ui.add_space(crate::theme::spacing::XS);
        ui.add(egui::Label::new(egui::RichText::new(status).color(if ok { tokens.success } else { tokens.warning })).wrap());
        ui.add_space(crate::theme::spacing::XS);
        ui.horizontal_wrapped(|ui| {
            if crate::components::button_with(
                ui,
                t("Remember key in system keychain"),
                crate::components::Kind::Secondary,
                None,
                crate::components::Density::Compact,
                provider.key_env_set,
            )
            .clicked()
            {
                action = Some(AppDialogResult::AiKey(AiKeyAction::Remember(provider.id.clone())));
            }
            if crate::components::button_with(
                ui,
                t("Forget stored key"),
                crate::components::Kind::Ghost,
                None,
                crate::components::Density::Compact,
                provider.key_stored,
            )
            .clicked()
            {
                action = Some(AppDialogResult::AiKey(AiKeyAction::Forget(provider.id.clone())));
            }
        });
    }
    action
}

pub(crate) const TEMPLATES: [TemplateKind; 8] = [
    TemplateKind::Article,
    TemplateKind::Report,
    TemplateKind::Letter,
    TemplateKind::Book,
    TemplateKind::Beamer,
    TemplateKind::TypstNote,
    TemplateKind::TypstReport,
    TemplateKind::TypstLetter,
];

const SHORTCUT_ROWS: [(&str, &str); 21] = [
    ("Ctrl/⌘ S", "Save"),
    ("Ctrl/⌘ Shift S", "Save all"),
    ("Ctrl/⌘ Enter", "Compile"),
    ("Ctrl/⌘ B", "Bold"),
    ("Ctrl/⌘ I", "Italics"),
    ("Ctrl/⌘ O", "Open project"),
    ("Ctrl/⌘ F", "Find in file"),
    ("Ctrl/⌘ Shift F", "Find and replace"),
    ("Ctrl/⌘ Shift G", "Find in project"),
    ("Ctrl/⌘ Shift M", "Focus mode"),
    ("F12", "Go to definition"),
    ("Ctrl/⌘ W", "Close tab"),
    ("Ctrl/⌘ Tab", "Next tab"),
    ("Ctrl/⌘ Shift Tab", "Previous tab"),
    ("Ctrl/⌘ 1–9", "Switch to tab"),
    ("Ctrl/⌘ + / −", "Zoom PDF"),
    ("Ctrl/⌘ 0", "Fit PDF width"),
    ("Tab / ↑ ↓ / Enter", "Insert a suggestion"),
    ("Ctrl/⌘ Shift L", "Show the build log"),
    ("Ctrl/⌘ Shift P", "Show the PDF preview"),
    ("Esc", "Dismiss a dialog or suggestion"),
];

#[cfg(test)]
mod tests {
    use super::*;

    fn comment() -> crate::comments_store::Comment {
        crate::comments_store::Comment {
            file: "main.tex".into(),
            start: 0,
            end: 1,
            quote: "a".into(),
            text: "note".into(),
            resolved: false,
            replies: Vec::new(),
            suggestion: None,
            decision: None,
        }
    }

    #[test]
    fn closing_a_dirty_stateful_dialog_keeps_its_edits() {
        let comments = AppDialog::Comments {
            scope: None,
            list: vec![comment()],
            stale: vec![false],
            selected: None,
            text: String::new(),
            reply: String::new(),
            reply_to: None,
            suggestion: String::new(),
            anchor: None,
            focus: true,
            dirty: true,
            copy_only: false,
        };
        assert!(matches!(comments.cancel_result(), DialogResult::Ok(AppDialogResult::Comments(list, _)) if list == vec![comment()]));
        let clean_comments = AppDialog::Comments {
            scope: None,
            list: vec![comment()],
            stale: vec![false],
            selected: None,
            text: String::new(),
            reply: String::new(),
            reply_to: None,
            suggestion: String::new(),
            anchor: None,
            focus: true,
            dirty: false,
            copy_only: false,
        };
        assert!(matches!(clean_comments.cancel_result(), DialogResult::Cancel));
        let snippets = AppDialog::Snippets {
            list: vec![crate::snippets_store::Snippet { name: "n".into(), body: "b".into() }],
            name: String::new(),
            body: String::new(),
            selected: None,
            focus: true,
            dirty: true,
        };
        assert!(matches!(snippets.cancel_result(), DialogResult::Ok(AppDialogResult::Snippets(list, None)) if list.len() == 1));
    }
}
