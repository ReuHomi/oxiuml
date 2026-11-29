use std::{
    io,
    path::{Path, PathBuf},
};

use oxiuml_render::{ContentRect, RenderMeasure, Theme};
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
            if let Some(i) = self
                .docs
                .iter()
                .position(|doc| doc.file.as_ref() == Some(&path))
            {
                self.active = i;
            } else {
                let code = files::read(&path)?;
                self.add_document(code, Some(path.clone()));
            }
            self.settings.record_open(path.clone());
            self.persist();
            Ok(path)
        })();
        self.file_result(FileOperation::Open, path, result);
    }

    pub(super) fn save_file(&mut self, save_as: bool) {
        let current = self.docs[self.active].file.clone();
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
                return;
            };
            if !files::is_mmd(&path) {
                path.set_extension("mmd");
                if current.as_ref() != Some(&path) && !self.confirm_changed_target(&path) {
                    return;
                }
            }
            path
        };
        // Saving should record fixed positions without redrawing. Stage the generated
        // comments first; only push them to the editor after the atomic save succeeds.
        let result = self.save_to(&path);
        self.file_result(FileOperation::Save, &path, result);
    }

    fn save_to(&mut self, path: &Path) -> io::Result<PathBuf> {
        let path = std::path::absolute(path)?;
        let doc = &mut self.docs[self.active];
        doc.save(&path)?;
        doc.file = Some(path.clone());
        self.settings.open_file_home = path.parent().map(Path::to_owned);
        self.persist();
        Ok(path)
    }

    pub(super) fn export_file(&mut self) {
        let doc = &self.docs[self.active];
        if doc.canvas.displayed().elements().is_empty() {
            let message = Msg::Gui(Label::EmptyExport);
            self.show_error(&message);
            return;
        }
        let stem = doc
            .file
            .as_deref()
            .and_then(Path::file_stem)
            .and_then(std::ffi::OsStr::to_str)
            .unwrap_or("diagram");
        let Some(mut path) = self
            .dialog(Label::ExportTitle)
            .set_file_name(format!("{stem}.png"))
            .add_filter(Label::PngFilter.text(self.lang), &["png"])
            .add_filter(Label::JpgFilter.text(self.lang), &["jpg", "jpeg"])
            .add_filter(Label::AllFiles.text(self.lang), &["*"])
            .save_file()
        else {
            return;
        };
        if path.extension().is_none() {
            path.set_extension("png");
            if !self.confirm_changed_target(&path) {
                return;
            }
        }
        let result = self.export_to(&path);
        self.file_result(FileOperation::Export, &path, result);
    }

    fn export_to(&mut self, path: &Path) -> io::Result<PathBuf> {
        let path = std::path::absolute(path)?;
        let jpg = path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("jpg") || ext.eq_ignore_ascii_case("jpeg"));
        if !jpg
            && !path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("png"))
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                Label::RasterOnly.text(self.lang),
            ));
        }
        let elements = self.docs[self.active].canvas.displayed().elements();
        if elements.is_empty() {
            return Err(io::Error::other(Label::EmptyExport.text(self.lang)));
        }
        let [left, top, right, bottom] = elements.iter().fold(
            [f64::INFINITY, f64::INFINITY, -20.0, -20.0],
            |[left, top, right, bottom], element| {
                let bounds = element.bounds;
                let x = f64::from(bounds.origin.x);
                let y = f64::from(bounds.origin.y);
                [
                    left.min(x),
                    top.min(y),
                    right.max(x + f64::from(bounds.size.width)),
                    bottom.max(y + f64::from(bounds.size.height)),
                ]
            },
        );
        let width = right - left;
        let height = bottom - top;
        if (width + 40.0) * (height + 40.0) > 80_000_000.0 {
            return Err(io::Error::other(Label::TooLargeImage.text(self.lang)));
        }
        let measure = RenderMeasure::new(&self.fonts);
        let display = oxiuml_render::draw_layout(elements, &Theme::light(), &measure);
        let image = oxiuml_render::rasterize(
            &display,
            ContentRect::new(left, top, width, height),
            1.0,
            &self.fonts,
        )
        .map_err(io::Error::other)?;
        if jpg {
            image.write_jpg(&path)
        } else {
            image.write_png(&path)
        }
        .map_err(io::Error::other)?;
        self.settings.open_file_home = path.parent().map(Path::to_owned);
        self.persist();
        Ok(path)
    }

    fn file_result(&mut self, operation: FileOperation, path: &Path, result: io::Result<PathBuf>) {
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
        self.docs[self.active].status = Notice::File(message);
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
