//! A tray that only remembers what it shows.

use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::TestAppContext;
use tokio::sync::mpsc::UnboundedSender;

use crate::tray::{Pick, Tray};

#[derive(Clone, Default)]
pub struct FakeTray {
    line: Rc<RefCell<Option<String>>>,
    picks: Rc<RefCell<Option<UnboundedSender<Pick>>>>,
    broken: bool,
}

impl FakeTray {
    /// A desktop without a place for tray icons.
    pub fn broken() -> Self {
        Self {
            broken: true,
            ..Self::default()
        }
    }

    pub fn put_up(&self, picks: UnboundedSender<Pick>) -> Result<Box<dyn Tray>, String> {
        if self.broken {
            return Err("no StatusNotifierWatcher".into());
        }
        *self.picks.borrow_mut() = Some(picks);
        Ok(Box::new(self.clone()))
    }

    /// The line on top of the menu.
    pub fn line(&self) -> String {
        self.line.borrow().clone().unwrap_or_default()
    }

    pub fn pick(&self, pick: Pick, cx: &mut TestAppContext) {
        let sender = self.picks.borrow().clone().expect("a tray");
        sender.send(pick).expect("the app listens");
        cx.run_until_parked();
    }
}

impl Tray for FakeTray {
    fn show(&self, status: Option<&str>) {
        *self.line.borrow_mut() = status.map(String::from);
    }
}
