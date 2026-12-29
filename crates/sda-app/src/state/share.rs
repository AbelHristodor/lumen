//! The receive card. It runs the upload server while it is open and shows
//! the Lumen folder in the explorer.

use crate::app::App;
use crate::msg::{ExplorerMsg, Msg, ShareMsg};
use crate::share::{self, Event, Page, Setup};
use crate::state::explorer;
use iced::Task;
use iced::widget::qr_code;
use sda_core::share::{
    CONNECTIONS, GRACE, IDLE, MAX_BYTES, SESSION_BYTES, SESSION_FILES, SLACK, STALL,
};

#[derive(Default)]
pub enum Body {
    #[default]
    Closed,
    /// The server looks for its address.
    Starting,
    Ready {
        url: String,
        qr: qr_code::Data,
    },
    Failed,
}

#[derive(Default)]
pub struct ShareState {
    pub body: Body,
    /// Counts openings. A Ready or Failed of another opening is dropped.
    pub seq: u64,
    /// Names of the files saved since the card opened.
    pub received: Vec<String>,
    /// Dropping it stops the server.
    stop: Option<tokio::sync::oneshot::Sender<()>>,
}

impl ShareState {
    pub fn is_open(&self) -> bool {
        !matches!(self.body, Body::Closed)
    }
}

pub fn close(app: &mut App) {
    app.share.body = Body::Closed;
    app.share.stop = None;
}

pub fn update(app: &mut App, msg: ShareMsg) -> Task<Msg> {
    match msg {
        ShareMsg::Open => {
            if app.tour.is_some() || app.share.is_open() {
                return Task::none();
            }
            let (stop, rx) = tokio::sync::oneshot::channel();
            let v = &mut app.share;
            v.seq += 1;
            v.body = Body::Starting;
            v.received.clear();
            v.stop = Some(stop);
            let seq = v.seq;
            let s = &app.core.strings;
            let setup = Setup {
                dir: app.core.paths.inbox.clone(),
                token: share::token(),
                page: Page {
                    title: s.share_page_title.clone(),
                    hint: s.share_page_hint.clone(),
                    send: s.share_page_send.clone(),
                    done: s.share_page_done.clone(),
                    failed: s.share_page_failed.clone(),
                },
                cap: MAX_BYTES,
                session_bytes: SESSION_BYTES,
                session_files: SESSION_FILES,
                stall: STALL,
                connections: CONNECTIONS,
                idle: IDLE,
                grace: GRACE,
                slack: SLACK,
            };
            let inbox = app.core.paths.inbox.clone();
            let shown = explorer::update(app, ExplorerMsg::Open(inbox));
            let served = Task::run(share::stream(setup, rx), move |e| {
                Msg::Share(ShareMsg::Event(seq, e))
            });
            return Task::batch([shown, served]);
        }
        ShareMsg::Close => close(app),
        ShareMsg::Event(_, Event::Received(name)) => {
            // An upload may end after the card closed. Its file is still new.
            if app.share.is_open() {
                app.share.received.push(name);
            }
            if app.explorer.dir == app.core.paths.inbox {
                return explorer::update(app, ExplorerMsg::Refresh);
            }
        }
        ShareMsg::Event(seq, _) if seq != app.share.seq || !app.share.is_open() => {}
        ShareMsg::Event(_, Event::Ready(url)) => match qr_code::Data::new(&url) {
            Ok(qr) => {
                app.share.body = Body::Ready { url, qr };
                // The explorer may have listed the Lumen folder before the server made it.
                if app.explorer.dir == app.core.paths.inbox {
                    return explorer::update(app, ExplorerMsg::Refresh);
                }
            }
            Err(e) => {
                log::warn!("share url has no QR code: {e}");
                // No phone can find a server it cannot scan.
                app.share.stop = None;
                app.share.body = Body::Failed;
            }
        },
        ShareMsg::Event(_, Event::Failed(e)) => {
            log::warn!("share failed: {e}");
            app.share.body = Body::Failed;
        }
    }
    Task::none()
}
