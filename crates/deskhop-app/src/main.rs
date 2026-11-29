//! deskhop-app: the window that shows the screens (layout editor, step U2).
//!
//! It draws this machine's monitors (fixed) and the remote machine's screen, which can be
//! dragged around and snaps against the local screens, like the Windows display settings.

use deskhop_core::Monitor;
use deskhop_core::layout::{Rect, bounds, snap_to_edges};
use deskhop_platform::{cursor_pos, list_monitors};
use eframe::egui;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([900.0, 500.0]),
        ..Default::default()
    };

    eframe::run_native(
        "deskhop",
        options,
        Box::new(|_creation_context| Ok(Box::new(DeskhopApp::new()))),
    )
}

struct DeskhopApp {
    local_monitors: Vec<Monitor>,
    /// The remote screen. Its size is fixed for now (later it comes from the `Hello`
    /// message); `x` and `y` are where it sits in the shared coordinate space.
    remote: Monitor,
    /// While dragging: where the user is holding the remote screen, before snapping.
    held_at: egui::Vec2,
}

impl DeskhopApp {
    fn new() -> DeskhopApp {
        let local_monitors = list_monitors();
        let mut remote = Monitor {
            x: 0,
            y: 0,
            width: 1366,
            height: 768,
        };

        // Start with the remote screen to the right of the local ones.
        if let Some(world) = bounds(&local_monitors) {
            let local_rects: Vec<Rect> = local_monitors.iter().map(Monitor::rect).collect();
            let (x, y) = snap_to_edges(
                &local_rects,
                remote.width as i32,
                remote.height as i32,
                (world.right, world.top),
            );
            remote.x = x;
            remote.y = y;
        }

        DeskhopApp {
            local_monitors,
            remote,
            held_at: egui::Vec2::ZERO,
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
                (self.remote.width as i32, self.remote.height as i32);

            // The view has room around the local screens for the remote one. It does not
            // depend on where the remote screen is, so the scale stays put while dragging.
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

            // Make the remote screen draggable, using where it is drawn right now.
            let remote_hit_area = egui::Rect::from_min_size(
                to_screen(self.remote.x, self.remote.y),
                remote_size,
            );
            let drag = ui
                .interact(
                    remote_hit_area,
                    ui.scope_id().with("remote_screen"),
                    egui::Sense::drag(),
                )
                .on_hover_cursor(egui::CursorIcon::Grab);

            if drag.drag_started() {
                self.held_at = egui::vec2(self.remote.x as f32, self.remote.y as f32);
            }
            if drag.dragged() {
                // Move by the mouse movement, converted back to real pixels, then snap.
                self.held_at += drag.drag_delta() / scale;
                let (x, y) = snap_to_edges(
                    &local_rects,
                    remote_width,
                    remote_height,
                    (self.held_at.x.round() as i32, self.held_at.y.round() as i32),
                );
                self.remote.x = x;
                self.remote.y = y;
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

            // Draw the remote screen where it ended up.
            let remote_rect =
                egui::Rect::from_min_size(to_screen(self.remote.x, self.remote.y), remote_size);
            draw_screen(
                &painter,
                remote_rect,
                egui::Color32::from_rgb(150, 70, 175),
                egui::Color32::from_rgb(210, 150, 230),
                format!("Remote\n{} x {}", self.remote.width, self.remote.height),
            );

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
                format!("Remote screen at ({}, {})", self.remote.x, self.remote.y),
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
