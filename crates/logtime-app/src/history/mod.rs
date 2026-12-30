//! "Lịch sử ghi": every write with what became of each of its items. What failed can be sent again;
//! nothing can be undone.

mod batch;

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::Button;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use logtime_service::model::Batch;

use crate::GoReport;
use crate::field_form::{FieldForm, refused_subtasks};
use crate::model::batches::Batches;
use crate::widgets::{Tone, card, icon_button, note, page_title, skeleton};

pub struct HistoryPage {
    model: Entity<Batches>,
    /// The batch shown in full: the newest until the user picks one. Some(None) when all are closed.
    open: Option<Option<i64>>,
    /// Fields the open batch's refused sub-tasks still need.
    fields: Entity<FieldForm>,
    _subs: Vec<Subscription>,
}

impl HistoryPage {
    pub fn new(model: Entity<Batches>, cx: &mut Context<Self>) -> Self {
        let fields = cx.new(|_| FieldForm::default());
        let subs = vec![
            cx.observe(&model, |this, _, cx| this.follow(cx)),
            cx.observe(&fields, |_, _, cx| cx.notify()),
        ];
        Self {
            model,
            open: None,
            fields,
            _subs: subs,
        }
    }

    fn open_id(&self, cx: &App) -> Option<i64> {
        let newest = || Some(self.model.read(cx).list.as_ref()?.first()?.id);
        self.open.unwrap_or_else(newest)
    }

    /// Looks up the fields of the open batch, unless it is being written.
    fn follow(&mut self, cx: &mut Context<Self>) {
        cx.notify();
        let (open, model) = (self.open_id(cx), self.model.read(cx));
        if model.busy.is_some() {
            return;
        }
        let batch = model.list.iter().flatten().find(|b| Some(b.id) == open);
        let refused = batch.map(|b| refused_subtasks(&b.ops)).unwrap_or_default();
        self.fields.update(cx, |form, cx| form.ask(refused, cx));
    }

    fn toggle(&mut self, id: i64, cx: &mut Context<Self>) {
        self.open = Some((self.open_id(cx) != Some(id)).then_some(id));
        self.follow(cx);
    }

    fn empty(&self, cx: &App) -> AnyElement {
        let text =
            "Chưa ghi lần nào. Mỗi lần ghi lên Redmine sẽ nằm ở đây; bắt đầu từ trang Ghi logtime.";
        let start = Button::new("history-start")
            .small()
            .label("Ghi logtime")
            .on_click(|_, _, cx| cx.dispatch_action(&GoReport));
        card(cx)
            .id("history-none")
            .test_support()
            .flex_grow(1.)
            .items_center()
            .justify_center()
            .child(note("history-empty", text, Tone::Muted, cx))
            .child(start)
            .into_any_element()
    }

    fn list(
        &mut self,
        batches: &[Batch],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let open = self.open_id(cx);
        let mut cards = Vec::new();
        for batch in batches {
            cards.push(self.batch(batch, open == Some(batch.id), window, cx));
        }
        let more = self.model.read(cx).has_more().then(|| {
            let more = Button::new("history-more")
                .small()
                .label("Xem các lần ghi cũ hơn");
            h_flex().child(more.on_click(cx.listener(|this, _, _, cx| {
                this.model.update(cx, |m, cx| m.show_more(cx));
            })))
        });
        v_flex()
            .gap_2()
            .children(cards)
            .children(more)
            .into_any_element()
    }
}

impl Render for HistoryPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let model = self.model.read(cx);
        let (error, list) = (model.error.clone(), model.list.clone());
        let body = match &list {
            None if error.is_some() => None,
            None => Some(skeleton("history-loading", 5, cx).into_any_element()),
            Some(list) if list.is_empty() => Some(self.empty(cx)),
            Some(list) => Some(self.list(list, window, cx)),
        };
        let error = error.map(|text| {
            let again = Button::new("history-reload").small().label("Thử lại");
            v_flex()
                .gap_2()
                .child(note("history-error", text, Tone::Bad, cx))
                .when(list.is_none(), |v| {
                    v.child(h_flex().child(again.on_click(cx.listener(|this, _, _, cx| {
                        this.model.update(cx, |m, cx| m.reload(cx));
                    }))))
                })
        });
        let refresh = icon_button("history-refresh", "codicons/refresh.svg", "Làm mới");
        let refresh = refresh.on_click(cx.listener(|this, _, _, cx| {
            this.model.update(cx, |m, cx| m.reload(cx));
        }));
        let intro = "Kết quả từng lần ghi hoặc đổi tên task. Mục lỗi thử lại được.";
        v_flex()
            .id("page-history")
            .test_support()
            .size_full()
            .p_3()
            .gap_3()
            .child(
                h_flex()
                    .justify_between()
                    .child(page_title("Lịch sử ghi"))
                    .child(refresh),
            )
            .child(note("history-intro", intro, Tone::Muted, cx))
            .children(error)
            .child(
                div()
                    .id("history-list")
                    .test_support()
                    .flex_1()
                    .min_h_0()
                    .child(v_flex().size_full().overflow_y_scrollbar().children(body)),
            )
    }
}
