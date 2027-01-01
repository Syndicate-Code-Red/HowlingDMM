//! Only compiled for interactive regression tests. Injects pointer events
//! into this application's own egui input stream.
use super::*;
mod stress;
use stress::Stress;
#[derive(Default)]
pub(super) struct Driver {
    step: usize,
    pub(crate) stress: Option<Stress>,
}
impl Driver {
    pub fn ready(&self) -> bool {
        std::env::var("HOWLING_CLICKS")
            .ok()
            .is_none_or(|s| self.step >= s.split(';').count() * 3)
    }
    pub fn feed(&mut self, ctx: &egui::Context, input: &mut egui::RawInput, t: &Tab) {
        for event in &input.events {
            if let egui::Event::Screenshot {
                user_data, image, ..
            } = event
                && let Some(data) = &user_data.data
                && let Some((at, rev)) = data.downcast_ref::<(std::time::Instant, u64)>()
            {
                eprintln!(
                    "readback_us={} expected={} observed={} size={:?}",
                    at.elapsed().as_micros(),
                    rev,
                    t.doc.revision(),
                    image.size
                );
            }
        }
        let Ok(script) = std::env::var("HOWLING_CLICKS") else {
            return;
        };
        let Some(pair) = script.split(';').nth(self.step / 3) else {
            return;
        };
        let phase = self.step % 3;
        input.events.clear();
        input.focused = true;
        input.modifiers = Default::default();
        if phase == 0 {
            eprintln!(
                "command={pair} rev={} dirty={} tool={:?} z={} center={:?} selection={:?}",
                t.doc.revision(),
                t.doc.dirty(),
                t.tool,
                t.cam.z,
                t.cam.center,
                t.gesture.selection
            );
        }
        self.step += 1;
        ctx.request_repaint();
        if pair == "wait" {
            return;
        }
        if let Some(text) = pair.strip_prefix("text=") {
            if phase == 1 {
                input.events.push(egui::Event::Text(text.to_owned()))
            }
            return;
        }
        if !pair.contains(',') {
            if phase == 0 {
                return;
            }
            let hold = pair.starts_with("hold=");
            let release = pair.starts_with("release=");
            if hold && phase == 2 || release && phase == 1 {
                return;
            }
            let key = egui::Key::from_name(
                pair.trim_start_matches("hold=")
                    .trim_start_matches("release=")
                    .rsplit('+')
                    .next()
                    .unwrap(),
            )
            .unwrap();
            input.modifiers.ctrl = pair.contains("Ctrl+");
            input.modifiers.command = input.modifiers.ctrl;
            input.modifiers.shift = pair.contains("Shift+");
            input.modifiers.alt = pair.contains("Alt+");
            input.events.push(egui::Event::Key {
                key,
                physical_key: Some(key),
                pressed: phase == 1,
                repeat: false,
                modifiers: input.modifiers,
            });
            return;
        }
        let (x, y) = pair
            .trim_start_matches(['R', 'D', 'U', 'H'])
            .split_once(',')
            .unwrap();
        let pos = egui::pos2(x.parse().unwrap(), y.parse().unwrap());
        if phase == 2 && std::env::var_os("HOWLING_LATENCY").is_some() && pos.x > 300. {
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::new((
                std::time::Instant::now(),
                t.doc.revision() + 1,
            ))));
        }
        input.events.push(egui::Event::PointerMoved(pos));
        if phase != 0
            && !pair.starts_with('H')
            && !(phase == 1 && pair.starts_with('U'))
            && !(phase == 2 && pair.starts_with('D'))
        {
            input.events.push(egui::Event::PointerButton {
                pos,
                button: if pair.starts_with('R') {
                    egui::PointerButton::Secondary
                } else {
                    egui::PointerButton::Primary
                },
                pressed: phase == 1,
                modifiers: Default::default(),
            })
        }
    }
}
