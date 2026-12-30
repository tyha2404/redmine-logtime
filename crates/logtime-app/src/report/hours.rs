//! The hours boxes: one per line, keeping what the user is typing.

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::*;
use logtime_service::draft::{hours_text, parse_hours};

use super::ReportPage;

/// One box, with the text last put in it, so that typing is not overwritten.
pub struct HoursBox {
    input: Entity<InputState>,
    shown: String,
    _sub: Subscription,
}

impl ReportPage {
    /// The box of line `id`, showing `hours` until the user types something else.
    pub(super) fn hours_box(
        &mut self,
        id: &str,
        hours: f64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<InputState> {
        let wanted = hours_text(hours).trim_end_matches('h').to_string();
        if !self.hours.contains_key(id) {
            let input = cx.new(|cx| InputState::new(window, cx).default_value(wanted.clone()));
            let item = id.to_string();
            let sub = cx.subscribe(&input, move |this, input, event: &InputEvent, cx| {
                if !matches!(event, InputEvent::Change) {
                    return;
                }
                let text = input.read(cx).value().to_string();
                let Some(hours) = parse_hours(&text) else {
                    return;
                };
                if let Some(b) = this.hours.get_mut(&item) {
                    b.shown = text;
                }
                this.model.update(cx, |m, cx| {
                    m.edit(|d| d.set_hours(&item, hours), cx);
                });
            });
            let entry = HoursBox {
                input,
                shown: wanted.clone(),
                _sub: sub,
            };
            self.hours.insert(id.to_string(), entry);
        }
        let entry = self.hours.get_mut(id).expect("just inserted");
        if parse_hours(&entry.shown) != parse_hours(&wanted) {
            entry.shown = wanted.clone();
            entry
                .input
                .update(cx, |input, cx| input.set_value(wanted, window, cx));
        }
        entry.input.clone()
    }
}
