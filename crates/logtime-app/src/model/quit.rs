//! The one place that decides what closing the window, Quit and a restart do.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Request {
    CloseWindow,
    Quit,
    /// Restart after installing an update.
    Restart,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct State {
    pub writing: bool,
    pub ai_running: bool,
    pub unsaved: bool,
    /// A question about leaving is already on screen.
    pub asking: bool,
    pub reminder_on: bool,
    pub has_tray: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// The window goes, the app keeps running for the reminder.
    Hide,
    Exit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    Writing,
    Unsaved,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    Do(Outcome),
    /// Ask first; do `then` only when the user agrees.
    Ask {
        why: Reason,
        then: Outcome,
    },
    /// Not now; the user is told to wait.
    Refuse,
    Ignore,
}

pub fn decide(request: Request, state: State) -> Decision {
    if state.asking {
        return Decision::Ignore;
    }
    // Closing only hides when there is a tray to come back from and a reminder to wait for.
    let outcome = match request {
        Request::CloseWindow if state.reminder_on && state.has_tray => Outcome::Hide,
        _ => Outcome::Exit,
    };
    if request == Request::Restart && (state.writing || state.ai_running) {
        return Decision::Refuse;
    }
    if state.writing {
        Decision::Ask {
            why: Reason::Writing,
            then: outcome,
        }
    } else if state.unsaved {
        Decision::Ask {
            why: Reason::Unsaved,
            then: outcome,
        }
    } else {
        Decision::Do(outcome)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quitting_never_cuts_off_a_write() {
        let idle = State::default();
        let background = State {
            reminder_on: true,
            has_tray: true,
            ..idle
        };
        assert_eq!(
            decide(Request::CloseWindow, idle),
            Decision::Do(Outcome::Exit)
        );
        assert_eq!(
            decide(Request::CloseWindow, background),
            Decision::Do(Outcome::Hide)
        );
        // No tray to come back from, or no reminder to wait for: closing quits.
        assert_eq!(
            decide(
                Request::CloseWindow,
                State {
                    has_tray: false,
                    ..background
                }
            ),
            Decision::Do(Outcome::Exit)
        );
        assert_eq!(
            decide(
                Request::CloseWindow,
                State {
                    reminder_on: false,
                    ..background
                }
            ),
            Decision::Do(Outcome::Exit)
        );
        assert_eq!(
            decide(Request::Quit, background),
            Decision::Do(Outcome::Exit)
        );

        for (request, then) in [
            (Request::Quit, Outcome::Exit),
            (Request::CloseWindow, Outcome::Hide),
        ] {
            let writing = State {
                writing: true,
                unsaved: true,
                ..background
            };
            assert_eq!(
                decide(request, writing),
                Decision::Ask {
                    why: Reason::Writing,
                    then
                }
            );
            let unsaved = State {
                unsaved: true,
                ..background
            };
            assert_eq!(
                decide(request, unsaved),
                Decision::Ask {
                    why: Reason::Unsaved,
                    then
                }
            );
            // Never a second question on top of the first.
            assert_eq!(
                decide(
                    request,
                    State {
                        asking: true,
                        ..writing
                    }
                ),
                Decision::Ignore
            );
        }

        assert_eq!(
            decide(
                Request::Restart,
                State {
                    writing: true,
                    ..idle
                }
            ),
            Decision::Refuse
        );
        assert_eq!(
            decide(
                Request::Restart,
                State {
                    ai_running: true,
                    ..idle
                }
            ),
            Decision::Refuse
        );
        let unsaved = State {
            unsaved: true,
            ..idle
        };
        assert_eq!(
            decide(Request::Restart, unsaved),
            Decision::Ask {
                why: Reason::Unsaved,
                then: Outcome::Exit
            }
        );
        assert_eq!(decide(Request::Restart, idle), Decision::Do(Outcome::Exit));
    }
}
