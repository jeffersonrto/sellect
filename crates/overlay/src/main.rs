use anyhow::{Result, anyhow};
use glib::{ControlFlow, Propagation, timeout_add_seconds_local};
use gtk::prelude::*;
use gtk4 as gtk;
use gtk4_layer_shell::LayerShell;
use sellect_core::{IpcRequest, IpcResponse, LookupResult, SOCKET_PATH};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::UnixStream,
};

const TIMEOUT_SECONDS: u32 = 3;
const WIDTH: i32 = 520;
const MAX_HEIGHT: i32 = 260;
const MARGIN: i32 = 24;

fn main() {
    let (full_text, copy_translation) = match fetch_last() {
        Ok(v) => v,
        Err(e) => (format!("sellect error:\n{e}"), String::new()),
    };

    let app = gtk::Application::builder()
        .application_id("dev.sellect.overlay")
        .build();

    app.connect_activate(move |app| {
        let win = gtk::ApplicationWindow::builder()
            .application(app)
            .title("sellect-overlay")
            .default_width(WIDTH)
            .default_height(200)
            .decorated(false)
            .build();

        win.init_layer_shell();
        win.set_layer(gtk4_layer_shell::Layer::Overlay);
        win.set_keyboard_mode(gtk4_layer_shell::KeyboardMode::OnDemand);

        set_top_right(&win);

        let frame = gtk::Frame::builder()
            .margin_top(12)
            .margin_bottom(12)
            .margin_start(12)
            .margin_end(12)
            .build();

        let scroller = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vscrollbar_policy(gtk::PolicyType::Automatic)
            .min_content_height(80)
            .max_content_height(MAX_HEIGHT)
            .build();

        let buffer = gtk::TextBuffer::new(None);
        buffer.set_text(&full_text);

        let text_view = gtk::TextView::builder()
            .buffer(&buffer)
            .editable(false)
            .cursor_visible(false)
            .wrap_mode(gtk::WrapMode::WordChar)
            .build();

        scroller.set_child(Some(&text_view));
        frame.set_child(Some(&scroller));
        win.set_child(Some(&frame));

        let pinned = std::rc::Rc::new(std::cell::Cell::new(false));

        timeout_add_seconds_local(TIMEOUT_SECONDS, {
            let win = win.clone();
            let pinned = pinned.clone();
            move || {
                if pinned.get() {
                    return ControlFlow::Continue;
                }
                win.close();
                ControlFlow::Break
            }
        });

        let controller = gtk::EventControllerKey::new();
        controller.connect_key_pressed({
            let win = win.clone();
            let pinned = pinned.clone();
            let copy_text = copy_translation.clone();
            move |_, key, _keycode, state| {
                if key == gtk::gdk::Key::Escape {
                    win.close();
                    return Propagation::Stop;
                }

                if key == gtk::gdk::Key::Return || key == gtk::gdk::Key::KP_Enter {
                    let shift = state.contains(gtk::gdk::ModifierType::SHIFT_MASK);

                    if shift {
                        pinned.set(!pinned.get());
                        return Propagation::Stop;
                    }

                    if !copy_text.trim().is_empty()
                        && let Some(display) = gtk::gdk::Display::default()
                    {
                        display.clipboard().set_text(&copy_text);
                    }

                    win.close();
                    return Propagation::Stop;
                }

                Propagation::Proceed
            }
        });
        win.add_controller(controller);

        win.present();
    });

    app.run();
}

fn set_top_right(win: &gtk::ApplicationWindow) {
    win.set_anchor(gtk4_layer_shell::Edge::Top, true);
    win.set_anchor(gtk4_layer_shell::Edge::Right, true);
    win.set_anchor(gtk4_layer_shell::Edge::Left, false);
    win.set_anchor(gtk4_layer_shell::Edge::Bottom, false);
    win.set_margin(gtk4_layer_shell::Edge::Top, MARGIN);
    win.set_margin(gtk4_layer_shell::Edge::Right, MARGIN);
}

fn fetch_last() -> Result<(String, String)> {
    let rt = tokio::runtime::Runtime::new()?;
    rt.block_on(async {
        let mut stream = UnixStream::connect(SOCKET_PATH).await?;

        let req = serde_json::to_vec(&IpcRequest::ShowLast)?;
        stream.write_all(&req).await?;
        stream.shutdown().await?;

        let mut buf = Vec::new();
        stream.read_to_end(&mut buf).await?;

        let resp: IpcResponse = serde_json::from_slice(&buf)?;
        match resp {
            IpcResponse::LookupResult(LookupResult {
                original,
                translation_pt,
                definition_en,
            }) => {
                let mut full = String::new();
                full.push_str(&original);
                full.push('\n');
                full.push_str("-> ");
                full.push_str(&translation_pt);

                if let Some(def) = definition_en {
                    full.push('\n');
                    full.push('\n');
                    full.push_str(&def);
                }

                Ok((full, translation_pt))
            }
            IpcResponse::Error(e) => Err(anyhow!(e)),
            IpcResponse::Pong => Ok(("pong".into(), String::new())),
        }
    })
}
