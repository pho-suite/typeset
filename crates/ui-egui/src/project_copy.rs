//! The Linux FP3a UI: explicit destination → read-only preview → explicit copy.
//! Workers never borrow the application or mutate the source session.
use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::Duration,
};

use pho_typeset_engine::project_copy::CopyPlan;

use crate::{
    PhoTypesetApp, components,
    dialogs::AppDialog,
    i18n::{t, tf},
};

const KEY: &str = "project-copy";

#[derive(Clone)]
pub(crate) enum CopyDialog {
    Destination { name: String, location: String, focus: bool },
    Preview(Arc<CopyPlan>),
    Busy { publishing: bool, cancelling: bool },
    Finished { message: String },
}

#[derive(Clone)]
pub(crate) enum CopyAction {
    Preview { parent: PathBuf, name: String },
    Confirm(Arc<CopyPlan>),
    Cancel,
}

enum Completed {
    Preview(Result<Arc<CopyPlan>, String>),
    Published(Result<PathBuf, String>),
}

pub(crate) struct CopyJob {
    cancel: Arc<AtomicBool>,
    done: mpsc::Receiver<Completed>,
    publishing: bool,
}

impl Drop for CopyJob {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

fn spawn(publishing: bool, task: impl FnOnce(&AtomicBool) -> Completed + Send + 'static) -> std::io::Result<CopyJob> {
    let cancel = Arc::new(AtomicBool::new(false));
    let flag = cancel.clone();
    let (tx, done) = mpsc::channel();
    std::thread::Builder::new().name("pho-typeset-project-copy".into()).spawn(move || {
        let _ = tx.send(task(&flag));
    })?;
    Ok(CopyJob { cancel, done, publishing })
}

impl CopyDialog {
    pub(crate) fn show(&mut self, ui: &mut egui::Ui) -> Option<CopyAction> {
        ui.set_max_width(crate::theme::size::PDF_PANE.min(ui.available_width()));
        let mut action = None;
        match self {
            Self::Destination { name, location, focus } => {
                ui.label(t("Only saved project sources will be copied. Resolve unsaved changes and drafts first."));
                ui.label(t("Project name"));
                components::field(ui, t("Project name"), name, components::FieldOptions { focus: std::mem::take(focus), ..Default::default() });
                ui.label(t("Parent folder"));
                components::field(ui, t("Parent folder"), location, Default::default());
                if components::button(ui, t("Choose folder…"), components::Kind::Secondary).clicked()
                    && !pho_ui::runtime::measure::active(ui.ctx())
                    && let Some(path) = rfd::FileDialog::new().pick_folder()
                    && let Some(text) = path.to_str()
                {
                    *location = text.to_owned();
                }
                ui.label(t("Choose a folder you own outside this project and a new name. Shared or network folders are unavailable."));
                ui.horizontal_wrapped(|ui| {
                    if components::secondary_button(ui, t("Cancel")).clicked() {
                        action = Some(CopyAction::Cancel);
                    }
                    ui.add_enabled_ui(!name.is_empty() && !location.is_empty(), |ui| {
                        if components::button(ui, t("Preview copy"), components::Kind::Primary).clicked() {
                            action = Some(CopyAction::Preview { parent: PathBuf::from(location.as_str()), name: name.clone() });
                        }
                    });
                });
            }
            Self::Preview(plan) => {
                ui.label(tf("Source: {path}", &[("path", &plan.source().display().to_string())]));
                ui.label(tf("Destination: {path}", &[("path", &plan.destination().display().to_string())]));
                ui.label(tf("Main: {file}", &[("file", plan.main())]));
                ui.label(tf("{count} files, {bytes} bytes", &[("count", &plan.entries().count().to_string()), ("bytes", &plan.bytes().to_string())]));
                ui.label(t("Review the exact list. Build settings and source files may contain sensitive text or executable configuration. The copy is not trusted or compiled automatically."));
                egui::ScrollArea::vertical().id_salt("copy-manifest").max_height(230.0).show(ui, |ui| {
                    for file in plan.entries() {
                        ui.label(egui::RichText::new(format!("{} · {} B", file.relative, file.bytes)).monospace());
                        ui.add(egui::Label::new(egui::RichText::new(&file.sha256).monospace().small().weak()).wrap());
                    }
                    ui.add_space(crate::theme::spacing::SM);
                    ui.label(t("Excluded files and folders (not copied)"));
                    for name in plan.excluded() {
                        ui.label(egui::RichText::new(name).monospace().small());
                    }
                });
                ui.label(t("No source, project history, review, recovery, registry or existing destination will be changed."));
                ui.horizontal_wrapped(|ui| {
                    if components::secondary_button(ui, t("Cancel")).clicked() {
                        action = Some(CopyAction::Cancel);
                    }
                    if components::button(ui, t("Create copy"), components::Kind::Primary).clicked() {
                        action = Some(CopyAction::Confirm(plan.clone()));
                    }
                });
            }
            Self::Busy { publishing, cancelling } => {
                components::spinner(ui);
                ui.label(if *cancelling {
                    t("Cancelling copy…")
                } else if *publishing {
                    t("Creating verified copy…")
                } else {
                    t("Preparing copy preview…")
                });
                if components::secondary_button(ui, t("Cancel")).clicked() {
                    action = Some(CopyAction::Cancel);
                }
            }
            Self::Finished { message } => {
                ui.label(message.as_str());
                if components::secondary_button(ui, t("Close")).clicked() {
                    action = Some(CopyAction::Cancel);
                }
            }
        }
        action
    }
}

impl PhoTypesetApp {
    pub(crate) fn open_project_copy(&mut self) {
        if self.copy_job.is_some() || !self.session.can_copy_project() || self.lifecycle_blocked() || self.block_unsaved_feedback() {
            self.notify_error(t("Resolve unsaved changes and active work before copying."));
            return;
        }
        self.dialogs.open(AppDialog::ProjectCopy { state: CopyDialog::Destination { name: String::new(), location: String::new(), focus: true } });
    }

    fn copy_finished(&mut self, message: String) {
        self.dialogs.open(AppDialog::ProjectCopy { state: CopyDialog::Finished { message } });
    }

    pub(crate) fn apply_project_copy(&mut self, action: CopyAction) {
        match action {
            CopyAction::Cancel => {
                if let Some(job) = &self.copy_job {
                    job.cancel.store(true, Ordering::Relaxed);
                    self.dialogs.open(AppDialog::ProjectCopy { state: CopyDialog::Busy { publishing: job.publishing, cancelling: true } });
                }
            }
            CopyAction::Preview { parent, name } => {
                if self.copy_job.is_some() {
                    return;
                }
                let (Some(private), Some(recovery)) = (crate::library_directory(), crate::recovery_directory()) else {
                    self.copy_finished(t("Private application folders could not be verified.").to_owned());
                    return;
                };
                match self.session.prepare_project_copy(&parent, &name, vec![private, recovery]).and_then(|request| {
                    spawn(false, move |cancel| Completed::Preview(request.preview(cancel).map(Arc::new).map_err(|error| error.to_string())))
                }) {
                    Ok(job) => {
                        self.copy_job = Some(job);
                        self.dialogs.open(AppDialog::ProjectCopy { state: CopyDialog::Busy { publishing: false, cancelling: false } });
                    }
                    Err(error) => self.copy_finished(error.to_string()),
                }
            }
            CopyAction::Confirm(plan) => {
                if self.copy_job.is_some() {
                    return;
                }
                match self
                    .session
                    .verify_project_copy_confirmation(&plan)
                    .and_then(|()| spawn(true, move |cancel| Completed::Published(plan.publish(cancel).map_err(|error| error.to_string()))))
                {
                    Ok(job) => {
                        self.copy_job = Some(job);
                        self.dialogs.open(AppDialog::ProjectCopy { state: CopyDialog::Busy { publishing: true, cancelling: false } });
                    }
                    Err(error) => self.copy_finished(error.to_string()),
                }
            }
        }
    }

    pub(crate) fn poll_project_copy(&mut self, ctx: &egui::Context) {
        let Some(job) = &self.copy_job else {
            return;
        };
        let completion = match job.done.try_recv() {
            Ok(result) => Some(result),
            Err(mpsc::TryRecvError::Empty) => None,
            Err(mpsc::TryRecvError::Disconnected) => {
                Some(Completed::Published(Err(t("Copy worker stopped; inspect the selected destination before retrying.").to_owned())))
            }
        };
        let Some(completion) = completion else {
            ctx.request_repaint_after(Duration::from_millis(50));
            return;
        };
        let was_cancelled = job.cancel.load(Ordering::Relaxed);
        // Escape delivered while the busy dialog owned the window must not
        // dismiss a just-arrived publication/error result in this frame.
        ctx.input_mut(|input| {
            input.consume_key(egui::Modifiers::NONE, egui::Key::Escape);
        });
        let _ = pho_ui::runtime::keys::with_window_intents(ctx, false, |intents| intents.take(pho_behavior::Intent::Cancel));
        self.copy_job = None;
        self.dialogs.cancel_by_id(ctx, pho_ui::dialog::dialog_id(KEY));
        match completion {
            Completed::Preview(Ok(plan)) if !was_cancelled => {
                self.dialogs.open(AppDialog::ProjectCopy { state: CopyDialog::Preview(plan) });
            }
            Completed::Preview(Ok(_)) => {}
            Completed::Preview(Err(error)) if !was_cancelled => self.copy_finished(error),
            Completed::Preview(Err(_)) => {}
            Completed::Published(Ok(path)) => {
                let message = tf("Project copy created: {path}", &[("path", &path.display().to_string())]);
                self.notify(message.clone());
                self.copy_finished(message);
            }
            Completed::Published(Err(error)) => {
                self.notify_error(error.clone());
                self.copy_finished(error);
            }
        }
        ctx.request_repaint();
    }
}
