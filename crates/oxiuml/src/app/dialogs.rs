use std::{
    io,
    path::{Path, PathBuf},
};

use oxiuml_render::RenderMeasure;
use rfd::{FileDialog, MessageButtons, MessageDialog, MessageDialogResult, MessageLevel};

use super::{App, document::Notice, files};
use crate::i18n::{FileOperation, Label, Msg};

impl App {
    fn dialog(&self, title: Label) -> FileDialog {
        let mut dialog = FileDialog::new().set_title(title.text(self.lang));
        if let Some(home) = &self.settings.open_file_home {
            dialog = dialog.set_directory(home);
        }
        dialog
    }

    pub(super) fn open_dialog(&mut self) {
        if let Some(paths) = self
            .dialog(Label::OpenTitle)
            .add_filter(Label::MermaidFilter.text(self.lang), &["mmd"])
            .pick_files()
        {
            for path in paths {
                self.open_file(&path);
            }
        }
    }

    pub(super) fn open_file(&mut self, path: &Path) {
        let result = (|| {
            if !files::is_mmd(path) {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    Label::MmdOnly.text(self.lang),
                ));
            }
            let path = files::existing(path)?;
            if let Some(i) = self.docs.iter().position(|doc| {
                doc.file
                    .as_ref()
                    .is_some_and(|old| files::same_file(old, &path))
            }) {
                self.active = i;
            } else {
                let code = files::read(&path)?;
                let current = &self.docs[self.active];
                if current.file.is_none()
                    && current.code.trim().is_empty()
                    && current.canvas.displayed().elements().is_empty()
                {
                    self.next_doc_id += 1;
                    self.docs[self.active] =
                        super::Document::new(self.next_doc_id, code, Some(path.clone()));
                } else {
                    self.add_document(code, Some(path.clone()));
                }
            }
            self.settings.record_open(path.clone());
            self.persist();
            Ok(path)
        })();
        self.file_result(FileOperation::Open, path, result);
    }

    pub(super) fn save_file(&mut self, index: usize, save_as: bool) -> bool {
        let current = self.docs[index].file.clone();
        let path = if let Some(path) = &current
            && !save_as
        {
            path.clone()
        } else {
            let name = current
                .as_deref()
                .and_then(Path::file_name)
                .and_then(std::ffi::OsStr::to_str)
                .unwrap_or("diagram.mmd");
            let Some(mut path) = self
                .dialog(Label::SaveTitle)
                .set_file_name(name)
                .add_filter(Label::MermaidFilter.text(self.lang), &["mmd"])
                .add_filter(Label::AllFiles.text(self.lang), &["*"])
                .save_file()
            else {
                return false;
            };
            if !files::is_mmd(&path) {
                path.set_extension("mmd");
                if current.as_ref() != Some(&path) && !self.confirm_changed_target(&path) {
                    return false;
                }
            }
            path
        };
        let result = self.save_to(index, &path);
        let saved = result.is_ok();
        self.file_result_at(index, FileOperation::Save, &path, result);
        saved
    }

    fn save_to(&mut self, index: usize, path: &Path) -> io::Result<PathBuf> {
        let path = std::path::absolute(path)?;
        let doc = &mut self.docs[index];
        doc.save(&path, &RenderMeasure::new(&self.fonts))?;
        doc.file = Some(path.clone());
        self.settings.open_file_home = path.parent().map(Path::to_owned);
        self.persist();
        Ok(path)
    }

    pub(super) fn export_file(&mut self, requested: Option<crate::export::Format>) {
        use crate::export::{self, Format};

        let doc = &self.docs[self.active];
        if doc.canvas.displayed().elements().is_empty() {
            self.show_error(&Msg::Gui(Label::EmptyExport));
            return;
        }
        let stem = doc
            .file
            .as_deref()
            .and_then(Path::file_stem)
            .and_then(std::ffi::OsStr::to_str)
            .unwrap_or("diagram");
        let default = requested.unwrap_or(Format::Png);
        let mut dialog = self
            .dialog(Label::ExportTitle)
            .set_file_name(format!("{stem}.{}", default.extensions()[0]));
        let formats = [Format::Png, Format::Jpg, Format::Svg, Format::Pdf];
        for format in formats
            .into_iter()
            .filter(|f| requested.is_none_or(|r| r == *f))
        {
            dialog = dialog.add_filter(format.filter().text(self.lang), format.extensions());
        }
        let Some(mut path) = dialog
            .add_filter(Label::AllFiles.text(self.lang), &["*"])
            .save_file()
        else {
            return;
        };
        let typed = Format::of(&path);
        let format = requested.or(typed).unwrap_or(default);
        if typed != Some(format) && (requested.is_some() || path.extension().is_none()) {
            path.set_extension(format.extensions()[0]);
            if !self.confirm_changed_target(&path) {
                return;
            }
        }
        let result = (|| {
            let path = std::path::absolute(&path)?;
            if Format::of(&path).is_none() {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    Msg::OutputExtension.text(self.lang),
                ));
            }
            export::export(
                doc.canvas.displayed().elements(),
                format,
                1.0,
                &self.fonts,
                &path,
            )
            .map_err(|error| {
                if error.kind() == io::ErrorKind::FileTooLarge {
                    io::Error::other(Label::TooLargeImage.text(self.lang))
                } else {
                    error
                }
            })?;
            Ok(path)
        })();
        if let Ok(path) = &result {
            self.settings.open_file_home = path.parent().map(Path::to_owned);
            self.persist();
        }
        self.file_result(FileOperation::Export, &path, result);
    }

    fn file_result(&mut self, operation: FileOperation, path: &Path, result: io::Result<PathBuf>) {
        self.file_result_at(self.active, operation, path, result);
    }

    fn file_result_at(
        &mut self,
        index: usize,
        operation: FileOperation,
        path: &Path,
        result: io::Result<PathBuf>,
    ) {
        let (path, error) = match result {
            Ok(path) => (path, None),
            Err(error) => (
                path.to_path_buf(),
                Some(if error.kind() == io::ErrorKind::FileTooLarge {
                    Label::SizeLimit.text(self.lang).into()
                } else {
                    error.to_string()
                }),
            ),
        };
        let failed = error.is_some();
        let message = Msg::File {
            operation,
            path: path.display().to_string(),
            error,
        };
        if failed {
            self.show_error(&message);
        }
        self.docs[index].status = Notice::File(message);
    }

    // A native save dialog confirms its own target, not a filename changed afterward.
    fn confirm_changed_target(&self, path: &Path) -> bool {
        !path.exists()
            || MessageDialog::new()
                .set_title(Label::SaveTitle.text(self.lang))
                .set_description(format!(
                    "{}\n{}",
                    path.display(),
                    Label::ReplaceFile.text(self.lang)
                ))
                .set_level(MessageLevel::Warning)
                .set_buttons(MessageButtons::YesNo)
                .show()
                == MessageDialogResult::Yes
    }

    fn show_error(&self, message: &Msg<'_>) {
        MessageDialog::new()
            .set_level(MessageLevel::Error)
            .set_title(Label::AccessError.text(self.lang))
            .set_description(message.text(self.lang).as_ref())
            .show();
    }
}
