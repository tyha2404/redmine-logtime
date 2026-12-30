//! What moves, and that it does not when the system asks for less motion.

use std::time::Duration;

use gpui_kit::TestAppContext;

use crate::report_ui_tests::{analysed, analysis, machine, redmine};
use crate::test_support::{Bench, day_id, day_of_month};
use crate::{GoCalendar, GoHistory, GoReport};

/// How much of its cell the fill of day `day` takes.
fn level(bench: &Bench, cx: &mut TestAppContext, day: u32) -> f32 {
    let cell = bench.find(cx, day_id(day)).expect("the day").bounds();
    let fill = bench.find(cx, ("day-fill", day_id(day).1));
    fill.map_or(0., |fill| fill.bounds().size.height / cell.size.height)
}

fn step(bench: &Bench, cx: &mut TestAppContext, millis: u64) {
    cx.executor().advance_clock(Duration::from_millis(millis));
    bench.still(cx);
}

#[gpui_kit::test]
async fn things_move_into_place(cx: &mut TestAppContext) {
    let redmine = redmine();
    redmine.logged(&[
        (day_of_month(3), 42, 8.0, ""),
        (day_of_month(20), 42, 4.0, ""),
    ]);
    let bench = machine(&redmine).open(cx);
    bench.wait_for(cx, day_id(1));
    assert!(level(&bench, cx, 3) > 0.95, "tests see the final state");

    // The days rise one after another when the calendar opens.
    cx.update(|cx| {
        cx.set_reduce_motion(false);
        cx.dispatch_action(&GoHistory);
    });
    bench.still(cx);
    cx.update(|cx| cx.dispatch_action(&GoCalendar));
    bench.still(cx);
    bench.still(cx);
    assert!(level(&bench, cx, 3) < 0.05, "{}", level(&bench, cx, 3));
    step(&bench, cx, 130);
    let (early, late) = (level(&bench, cx, 3), level(&bench, cx, 20));
    assert!(early > 0.1 && early < 0.95, "on its way: {early}");
    assert!(late < 0.05, "its turn comes later: {late}");
    // They can be used all the while.
    bench.click(cx, day_id(20));
    assert_eq!(bench.find(cx, day_id(20)).unwrap().selected(), Some(true));
    step(&bench, cx, 1000);
    bench.still(cx);
    assert!(level(&bench, cx, 3) > 0.95);
    assert!((level(&bench, cx, 20) - 0.5).abs() < 0.05);

    // Less motion: there at once.
    cx.update(|cx| {
        cx.set_reduce_motion(true);
        cx.dispatch_action(&GoHistory);
    });
    bench.still(cx);
    cx.update(|cx| cx.dispatch_action(&GoCalendar));
    bench.still(cx);
    assert!(level(&bench, cx, 3) > 0.95);
}

#[gpui_kit::test]
async fn a_bar_follows_its_hours(cx: &mut TestAppContext) {
    let redmine = redmine();
    let ledger = redmine.ledger();
    let bench = machine(&redmine)
        .with_agent(&analysis(Some(42)), 0)
        .open(cx);
    analysed(&bench, cx);
    let bar = |cx: &mut TestAppContext| {
        let id = format!("rail-{}-planned", day_of_month(1));
        let id = gpui_kit::SharedString::from(id);
        f32::from(bench.find(cx, id).expect("the bar").bounds().size.width)
    };
    let whole = bar(cx);
    cx.update(|cx| cx.set_reduce_motion(false));
    bench.still(cx);
    assert_eq!(bar(cx), whole, "what is there already does not move");

    // 4h less to write: the bar shrinks from where it was.
    ledger.log(day_of_month(1), 43, 4.0);
    cx.update(|cx| cx.dispatch_action(&GoReport));
    let summary = |b: &Bench, cx: &mut TestAppContext| b.label(cx, "report-summary");
    let mut seen = Vec::new();
    for _ in 0..400 {
        std::thread::sleep(Duration::from_millis(5));
        step(&bench, cx, 40);
        if summary(&bench, cx).contains("4h") {
            seen.push(bar(cx));
        }
        if seen.len() > 20 {
            break;
        }
    }
    let last = *seen.last().expect("the hours changed");
    assert!((last - whole / 2.).abs() < 2., "{last} of {whole}");
    let between = seen.iter().filter(|w| **w > last + 4. && **w < whole - 1.);
    assert!(between.count() >= 2, "{seen:?}");
}
