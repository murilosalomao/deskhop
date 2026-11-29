//! deskhop-app: the window that shows the screens and lets you arrange them (layout editor).
//!
//! It draws this machine's monitors (fixed) and the remote machine's screens, which can be
//! dragged around and snap against the local screens, like the Windows display settings.
//!
//! Without arguments it is an offline preview. With the receiver's address it connects and
//! the pointer really crosses between the machines, following the layout shown here:
//!
//!     cargo run -p deskhop-app -- 192.168.1.50:4244
//!
//! An optional second argument, `X,Y`, sets where the receiver's screens start.

use deskhop_core::Monitor;
use deskhop_core::layout::{Rect, bounds, default_remote_origin, parse_position, snap_to_edges};
use deskhop_core::switcher::Side;
use deskhop_platform::{Session, cursor_pos, list_monitors};
use eframe::egui;

fn main() -> eframe::Result {
    let mut args = std::env::args().skip(1);
    let address = args.next();
    let origin = args.next().map(|text| {
        parse_position(&text).unwrap_or_else(|| {
            eprintln!("expected the position as X,Y (for example 4480,0), got {text:?}");
            std::process::exit(1);
        })
    });

    // A safety net for tests: with DESKHOP_AUTO_EXIT_SECONDS set, the program quits by
    // itself after that many seconds, which also gives the mouse back.
    if let Some(seconds) = std::env::var("DESKHOP_AUTO_EXIT_SECONDS")
        .ok()
        .and_then(|text| text.parse::<u64>().ok())
    {
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs(seconds));
            eprintln!("[deskhop] {seconds} seconds passed: exiting.");
            std::process::exit(0);
        });
    }

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([900.0, 500.0]),
        ..Default::default()
    };

    eframe::run_native(
        "deskhop",
        options,
        Box::new(move |_creation_context| {
            // The connection starts here, once the window system is up. The window library
            // resets Windows' Raw Input registration when it starts, which would silence
            // the raw mouse observer if we had registered it earlier.
            let session = match address {
                Some(address) => Some(Session::connect(&address, origin)?),
                None => None,
            };

            Ok(Box::new(DeskhopApp::new(session)))
        }),
    )
}

struct DeskhopApp {
    /// The live connection, if we were given an address.
    session: Option<Session>,
    local_monitors: Vec<Monitor>,
    /// The remote screens, each at its own position on the remote machine.
    remote_monitors: Vec<Monitor>,
    /// The area the remote screens cover, in the remote machine's own coordinates.
    remote_bounds: Rect,
    /// Where the top-left corner of `remote_bounds` sits in the shared coordinate space.
    origin: (i32, i32),
    /// While dragging: where the user is holding the remote screens, before snapping.
    held_at: egui::Vec2,
}

impl DeskhopApp {
    fn new(session: Option<Session>) -> DeskhopApp {
        let (local_monitors, remote_monitors, origin) = match &session {
            Some(session) => (
                session.local_monitors().to_vec(),
                session.remote_monitors().to_vec(),
                session.remote_origin(),
            ),
            None => {
                // Offline preview: a made-up 1366x768 laptop to the right of the local screens.
                let local = list_monitors();
                let remote = vec![Monitor {
                    x: 0,
                    y: 0,
                    width: 1366,
                    height: 768,
                }];
                let origin = default_remote_origin(&local, &remote).unwrap_or((0, 0));
                (local, remote, origin)
            }
        };

        let remote_bounds = bounds(&remote_monitors).unwrap_or(Rect {
            left: 0,
            top: 0,
            right: 1,
            bottom: 1,
        });

        DeskhopApp {
            session,
            local_monitors,
            remote_monitors,
            remote_bounds,
            origin,
            held_at: egui::Vec2::ZERO,
        }
    }

    /// Text for the corner of the window: what is connected and where the pointer is.
    fn status(&self) -> String {
        match &self.session {
            None => "Offline preview (give the receiver's address to connect)".to_string(),
            Some(session) if !session.is_connected() => "Connection lost".to_string(),
            Some(session) => match session.side() {
                Side::Local => "Connected, pointer on this machine".to_string(),
                Side::Remote => "Connected, pointer on the receiver".to_string(),
            },
        }
    }
}

impl eframe::App for DeskhopApp {
    /// Called for every frame: describe what the window should look like right now.
    fn ui(&mut self, root_ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default().show(root_ui, |ui| {
            ui.heading("Screens");

            // Take all the remaining space as a canvas to draw on.
            let (response, painter) =
                ui.allocate_painter(ui.available_size(), egui::Sense::hover());
            let canvas = response.rect;

            let Some(local_bounds) = bounds(&self.local_monitors) else {
                ui.label("No monitors found.");
                return;
            };
            let local_rects: Vec<Rect> = self.local_monitors.iter().map(Monitor::rect).collect();
            let (remote_width, remote_height) =
                (self.remote_bounds.width(), self.remote_bounds.height());

            // The view has room around the local screens for the remote ones. It does not
            // depend on where the remote screens are, so the scale stays put while dragging.
            let view = Rect {
                left: local_bounds.left - remote_width,
                top: local_bounds.top - remote_height,
                right: local_bounds.right + remote_width,
                bottom: local_bounds.bottom + remote_height,
            };
            let scale = 0.95
                * (canvas.width() / view.width() as f32)
                    .min(canvas.height() / view.height() as f32);
            let drawing_size = egui::vec2(view.width() as f32, view.height() as f32) * scale;
            let origin = canvas.center() - drawing_size / 2.0;

            // From real pixels (shared coordinate space) to points on the canvas.
            let to_screen = |x: i32, y: i32| {
                origin + egui::vec2((x - view.left) as f32, (y - view.top) as f32) * scale
            };
            let remote_size = egui::vec2(remote_width as f32, remote_height as f32) * scale;

            // Make the remote screens draggable as one block, using where they are drawn now.
            let remote_hit_area = egui::Rect::from_min_size(
                to_screen(self.origin.0, self.origin.1),
                remote_size,
            );
            let drag = ui
                .interact(
                    remote_hit_area,
                    ui.scope_id().with("remote_screens"),
                    egui::Sense::drag(),
                )
                .on_hover_cursor(egui::CursorIcon::Grab);

            if drag.drag_started() {
                self.held_at = egui::vec2(self.origin.0 as f32, self.origin.1 as f32);
            }
            if drag.dragged() {
                // Move by the mouse movement, converted back to real pixels, then snap.
                self.held_at += drag.drag_delta() / scale;
                let snapped = snap_to_edges(
                    &local_rects,
                    remote_width,
                    remote_height,
                    (self.held_at.x.round() as i32, self.held_at.y.round() as i32),
                );

                if snapped != self.origin {
                    self.origin = snapped;

                    // Tell the connection: crossing now follows the new layout.
                    if let Some(session) = &self.session {
                        session.set_remote_origin(snapped);
                    }
                }
            }

            // Draw the local screens.
            for (index, monitor) in self.local_monitors.iter().enumerate() {
                let rect = egui::Rect::from_min_size(
                    to_screen(monitor.x, monitor.y),
                    egui::vec2(monitor.width as f32, monitor.height as f32) * scale,
                );
                draw_screen(
                    &painter,
                    rect,
                    egui::Color32::from_rgb(60, 60, 70),
                    egui::Color32::from_rgb(140, 140, 160),
                    format!("{}\n{} x {}", index + 1, monitor.width, monitor.height),
                );
            }

            // Draw the remote screens where they ended up: each one keeps its place
            // relative to the others, shifted by wherever the block was dropped.
            for (index, monitor) in self.remote_monitors.iter().enumerate() {
                let x = self.origin.0 + (monitor.x - self.remote_bounds.left);
                let y = self.origin.1 + (monitor.y - self.remote_bounds.top);
                let rect = egui::Rect::from_min_size(
                    to_screen(x, y),
                    egui::vec2(monitor.width as f32, monitor.height as f32) * scale,
                );
                draw_screen(
                    &painter,
                    rect,
                    egui::Color32::from_rgb(150, 70, 175),
                    egui::Color32::from_rgb(210, 150, 230),
                    format!("Remote {}\n{} x {}", index + 1, monitor.width, monitor.height),
                );
            }

            // The local pointer, as a small dot.
            if let Ok((x, y)) = cursor_pos() {
                let position = to_screen(x, y);

                if canvas.contains(position) {
                    painter.circle_filled(position, 4.0, egui::Color32::from_rgb(255, 220, 60));
                    painter.circle_stroke(
                        position,
                        4.0,
                        egui::Stroke::new(1.0, egui::Color32::BLACK),
                    );
                }
            }

            // egui only redraws when something happens, so ask for the next frame to keep
            // the dot following the pointer.
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(16));

            painter.text(
                canvas.left_bottom() + egui::vec2(10.0, -10.0),
                egui::Align2::LEFT_BOTTOM,
                format!(
                    "{}. Remote screens at ({}, {})",
                    self.status(),
                    self.origin.0,
                    self.origin.1
                ),
                egui::FontId::proportional(14.0),
                egui::Color32::GRAY,
            );
        });
    }
}

/// Draws one screen as a filled, outlined rectangle with a label in the middle.
fn draw_screen(
    painter: &egui::Painter,
    rect: egui::Rect,
    fill: egui::Color32,
    outline: egui::Color32,
    label: String,
) {
    painter.rect_filled(rect, 4.0, fill);
    painter.rect_stroke(
        rect,
        4.0,
        egui::Stroke::new(1.5, outline),
        egui::StrokeKind::Inside,
    );
    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        egui::FontId::proportional(18.0),
        egui::Color32::WHITE,
    );
}
