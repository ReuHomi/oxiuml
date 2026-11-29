use std::{io, sync::mpsc, thread, time::Duration};

use eframe::egui;
use oxiuml_syntax::Parsed;

pub(super) const DEBOUNCE: Duration = Duration::from_millis(300);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Generation(pub u64);

pub(super) struct Request {
    pub id: u64,
    pub generation: Generation,
    pub code: String,
}

pub(super) struct Result {
    pub id: u64,
    pub generation: Generation,
    pub parsed: Option<Parsed>,
}

pub(super) struct Worker {
    sender: mpsc::Sender<Request>,
    pub results: mpsc::Receiver<Result>,
}

impl Worker {
    pub fn start(ctx: egui::Context) -> io::Result<Self> {
        let (sender, requests) = mpsc::channel();
        let (output, results) = mpsc::channel();
        thread::Builder::new()
            .name("oxiuml-parser".into())
            .spawn(move || {
                while let Ok(Request {
                    id,
                    generation,
                    code,
                }) = requests.recv()
                {
                    let parsed = (!code.trim().is_empty()).then(|| oxiuml_syntax::parse(&code));
                    if output
                        .send(Result {
                            id,
                            generation,
                            parsed,
                        })
                        .is_err()
                    {
                        break;
                    }
                    ctx.request_repaint();
                }
            })?;
        Ok(Self { sender, results })
    }

    pub fn send(&self, request: Request) -> bool {
        self.sender.send(request).is_ok()
    }
}
