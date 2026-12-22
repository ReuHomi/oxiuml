//! Copies of unsaved source in the settings folder, offered again after an abnormal exit.

use std::{
    collections::HashMap,
    fs, io,
    path::{Path, PathBuf},
    sync::mpsc::{self, SyncSender},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use eframe::egui::{self, Context};

use super::{
    App,
    document::Document,
    files::{self, DiskSnapshot, replace},
    instance::private_directory,
    worker::Generation,
};
use crate::i18n::Label;

/// The longest time that an edit waits before it is copied.
const DELAY: Duration = Duration::from_secs(1);

#[derive(Debug, PartialEq, serde::Deserialize, serde::Serialize)]
pub(super) struct Record {
    pub file: Option<PathBuf>,
    /// The file as last read or saved, to detect a change made before the recovery.
    pub snapshot: Option<DiskSnapshot>,
    pub code: String,
}

impl Record {
    /// The file already has this code, for example after a crash directly after a save.
    fn is_saved(&self) -> bool {
        self.file.as_deref().map_or(self.code.is_empty(), |path| {
            files::read(path).is_ok_and(|(code, _)| code == self.code)
        })
    }
}

enum Job {
    Write(PathBuf, Record),
    Remove(PathBuf),
}

impl Job {
    fn run(self) {
        let (path, result) = match self {
            Self::Write(path, record) => {
                let result = serde_json::to_vec(&record)
                    .map_err(io::Error::from)
                    .and_then(|data| replace(&path, &data));
                (path, result)
            }
            Self::Remove(path) => {
                let result = match fs::remove_file(&path) {
                    Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
                    result => result,
                };
                (path, result)
            }
        };
        if let Err(error) = result {
            eprintln!("{}: {error}", path.display());
        }
    }
}

struct Entry {
    path: PathBuf,
    written: Option<Generation>,
    due: Option<Instant>,
}

/// The process that holds the instance lock is the only user of this folder.
pub(super) struct Recovery {
    dir: PathBuf,
    next: u64,
    entries: HashMap<u64, Entry>,
    pending: Vec<(PathBuf, Record)>,
    sender: SyncSender<Job>,
    writer: JoinHandle<()>,
}

impl Recovery {
    pub fn start(dir: PathBuf) -> io::Result<Self> {
        private_directory(&dir)?;
        let mut next = 0;
        let mut pending = Vec::new();
        for entry in fs::read_dir(&dir)? {
            let path = entry?.path();
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            if name.starts_with(".tmp") {
                // The previous process stopped during a write.
                Job::Remove(path).run();
                continue;
            }
            let Some(number) = name
                .strip_suffix(".json")
                .and_then(|stem| stem.parse::<u64>().ok())
            else {
                continue;
            };
            next = next.max(number.saturating_add(1));
            match fs::read(&path)
                .and_then(|data| serde_json::from_slice::<Record>(&data).map_err(Into::into))
            {
                Ok(record) if record.is_saved() => Job::Remove(path).run(),
                Ok(record) => pending.push((number, path, record)),
                // Do not delete text that this version cannot read.
                Err(error) => eprintln!("{}: {error}", path.display()),
            }
        }
        pending.sort_by_key(|(number, ..)| *number);
        let (sender, jobs) = mpsc::sync_channel::<Job>(16);
        let writer = thread::Builder::new()
            .name("oxiuml-recovery".into())
            .spawn(move || jobs.into_iter().for_each(Job::run))?;
        Ok(Self {
            dir,
            next,
            entries: HashMap::new(),
            pending: pending
                .into_iter()
                .map(|(_, path, record)| (path, record))
                .collect(),
            sender,
            writer,
        })
    }

    pub fn is_pending(&self) -> bool {
        !self.pending.is_empty()
    }

    /// Match the copies to the open documents. Return the time until the next copy.
    pub fn update(&mut self, docs: &[Document], now: Instant) -> Option<Duration> {
        let sender = &self.sender;
        // If the queue is full, keep the entry and try again on a later frame.
        self.entries.retain(|id, entry| {
            docs.iter()
                .any(|doc| doc.id == *id && doc.has_unsaved_code())
                || entry.written.is_some()
                    && sender.try_send(Job::Remove(entry.path.clone())).is_err()
        });
        let mut wait: Option<Duration> = None;
        for doc in docs.iter().filter(|doc| doc.has_unsaved_code()) {
            let entry = self.entries.entry(doc.id).or_insert_with(|| {
                let path = self.dir.join(format!("{}.json", self.next));
                self.next += 1;
                Entry {
                    path,
                    written: None,
                    due: None,
                }
            });
            if entry.written == Some(doc.generation()) {
                continue;
            }
            let due = *entry.due.get_or_insert(now + DELAY);
            if due > now {
                let left = due.saturating_duration_since(now);
                wait = Some(wait.map_or(left, |wait| wait.min(left)));
            } else if sender
                .try_send(Job::Write(entry.path.clone(), doc.record()))
                .is_ok()
            {
                entry.written = Some(doc.generation());
                entry.due = None;
            } else {
                entry.due = Some(now + DELAY);
            }
        }
        wait
    }

    /// Remove the copies if the user approved the exit. If not, copy the last edits.
    /// Copies that the user did not answer about stay for the next start.
    pub fn finish(self, docs: &[Document], approved: bool) {
        for (id, entry) in self.entries {
            let job = if approved {
                Job::Remove(entry.path)
            } else if let Some(doc) = docs
                .iter()
                .find(|doc| doc.id == id && entry.written != Some(doc.generation()))
            {
                Job::Write(entry.path, doc.record())
            } else {
                continue;
            };
            let _ = self.sender.send(job);
        }
        drop(self.sender);
        let _ = self.writer.join();
    }

    fn discard(&mut self) {
        for (path, _) in self.pending.drain(..) {
            Job::Remove(path).run();
        }
    }

    /// The document continues to use the old copy, so a second crash loses nothing.
    fn adopt(&mut self, doc: &Document, path: PathBuf) {
        self.entries.insert(
            doc.id,
            Entry {
                path,
                written: Some(doc.generation()),
                due: None,
            },
        );
    }
}

impl App {
    pub(super) fn start_recovery(&mut self) {
        // Without the instance lock, the copies can belong to a different window.
        let Some(config) = self
            .settings_path
            .as_deref()
            .and_then(Path::parent)
            .filter(|_| self.primary.is_some())
        else {
            return;
        };
        let dir = config.join("recovery");
        match Recovery::start(dir.clone()) {
            Ok(recovery) => self.recovery = Some(recovery),
            Err(error) => eprintln!("{}: {error}", dir.display()),
        }
    }

    pub(super) fn recovery_pending(&self) -> bool {
        self.recovery.as_ref().is_some_and(Recovery::is_pending)
    }

    pub(super) fn update_recovery(&mut self, ctx: &Context) {
        if let Some(wait) = self
            .recovery
            .as_mut()
            .and_then(|recovery| recovery.update(&self.docs, Instant::now()))
        {
            ctx.request_repaint_after(wait);
        }
    }

    pub(super) fn recovery_prompt(&mut self, ctx: &Context) {
        let Some(recovery) = self.recovery.as_mut().filter(|r| r.is_pending()) else {
            return;
        };
        let lang = self.lang;
        // Only an answer closes this prompt. Escape must not discard the text.
        let answer = egui::Modal::new(egui::Id::unique("recovery")).show(ctx, |ui| {
            ui.set_max_width(460.0);
            ui.label(Label::RecoverQuestion.text(lang));
            ui.add_space(4.0);
            egui::ScrollArea::vertical()
                .max_height(200.0)
                .show(ui, |ui| {
                    for (_, record) in &recovery.pending {
                        ui.label(record.file.as_deref().map_or_else(
                            || Label::NewDiagram.text(lang).to_owned(),
                            |path| path.display().to_string(),
                        ));
                    }
                });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button(Label::Recover.text(lang)).clicked() {
                    return Some(true);
                }
                ui.button(Label::DiscardRecovery.text(lang))
                    .clicked()
                    .then_some(false)
            })
            .inner
        });
        let answer = answer.inner.or_else(|| {
            ctx.input_mut(|input| {
                input
                    .consume_key(egui::Modifiers::NONE, egui::Key::Enter)
                    .then_some(true)
            })
        });
        match answer {
            Some(true) => self.recover(),
            Some(false) => recovery.discard(),
            None => {}
        }
    }

    fn recover(&mut self) {
        let Some(recovery) = &mut self.recovery else {
            return;
        };
        for (path, record) in std::mem::take(&mut recovery.pending) {
            self.next_doc_id += 1;
            let doc = Document::recover(self.next_doc_id, record);
            recovery.adopt(&doc, path);
            show(&mut self.docs, &mut self.active, doc);
        }
    }
}

/// Replace the unchanged tab for the same file, or add a tab.
fn show(docs: &mut Vec<Document>, active: &mut usize, doc: Document) {
    let same = docs.iter().position(|old| {
        !old.dirty()
            && old
                .file
                .as_deref()
                .zip(doc.file.as_deref())
                .is_some_and(|(old, new)| files::same_file(old, new))
    });
    if let Some(index) = same {
        docs[index] = doc;
        *active = index;
    } else {
        super::add_tab(docs, active, doc);
    }
}

#[cfg(test)]
mod tests;
