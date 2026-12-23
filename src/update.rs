//! Checking for a new version from the pause menu, and installing it. The
//! game never checks by itself. An update runs only while its card is open, so
//! Android never closes the game without the player's say.
use crate::input::Action;
pub use gpui_mobile_updater::{Reason, State, Update};

/// What the player asked the updater to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Request {
    Check,
    Install,
    Cancel,
}

/// The running version.
const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Default)]
pub struct Updates {
    state: State,
    open: bool,
    /// Whether the card was opened from a run, which installing would end.
    during_run: bool,
    request: Option<Request>,
}

/// The control in the pause menu.
#[derive(Debug, PartialEq, Eq)]
pub struct Entry {
    pub title: String,
    pub detail: String,
    pub offered: bool,
}

/// Everything on the card besides its frame.
pub struct Card {
    pub title: String,
    pub text: String,
    /// Bytes received and expected.
    pub progress: Option<(u64, u64)>,
    /// The upper control accepts or repeats a step. The lower one leaves.
    pub accept: Option<&'static str>,
    pub leave: Option<&'static str>,
}

/// The game's typeface has printable ASCII only.
fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\n' | ' '..='~' => out.push(c),
            '‘' | '’' => out.push('\''),
            '“' | '”' => out.push('"'),
            '–' | '—' | '•' => out.push('-'),
            '×' => out.push('x'),
            '…' => out.push_str("..."),
            c if c.is_whitespace() => out.push(' '),
            _ => {}
        }
    }
    out
}

impl Updates {
    pub fn is_offered(&self) -> bool {
        self.state.update().is_some()
    }
    pub fn is_open(&self) -> bool {
        self.open
    }
    pub fn set(&mut self, state: State) {
        self.state = state;
        self.open &= self.is_offered();
    }
    /// Look for a new version, or show the one already found.
    pub(crate) fn tap(&mut self, during_run: bool) {
        if self.is_offered() {
            self.open = true;
            self.during_run = during_run;
        } else if self.state != State::Checking {
            self.request = Some(Request::Check);
        }
    }
    /// Drop the answer to an earlier check once the player has moved on.
    pub(crate) fn forget_answer(&mut self) {
        if matches!(self.state, State::Current | State::Unreachable) {
            self.state = State::Idle;
        }
    }
    pub fn entry(&self) -> Entry {
        let (title, detail) = match &self.state {
            State::Idle => ("CHECK FOR UPDATES", format!("Version {VERSION}")),
            State::Checking => ("CHECKING...", format!("Version {VERSION}")),
            State::Current => ("UP TO DATE", format!("Version {VERSION}")),
            State::Unreachable => ("CHECK FAILED", format!("Version {VERSION} - Try again")),
            State::Available(u)
            | State::Permission(u)
            | State::Downloading { update: u, .. }
            | State::Installing(u)
            | State::Confirming(u)
            | State::Failed(u, _) => {
                return Entry {
                    title: format!("UPDATE TO {}", plain(&u.version)),
                    detail: format!("You have {VERSION}"),
                    offered: true,
                };
            }
        };
        Entry {
            title: title.into(),
            detail,
            offered: false,
        }
    }
    /// Android is replacing the app and can no longer be stopped.
    fn is_committed(&self) -> bool {
        matches!(self.state, State::Installing(_))
    }
    pub(crate) fn accept(&mut self) {
        self.request = Some(Request::Install);
    }
    pub(crate) fn leave(&mut self) {
        if !self.is_committed() {
            self.open = false;
            self.request = Some(Request::Cancel);
        }
    }
    pub fn take_request(&mut self) -> Option<Request> {
        self.request.take()
    }
    pub(crate) fn actions(&self) -> [Action; 3] {
        let card = self.card();
        let action = |label: Option<_>, action| label.map_or(Action::None, |_| action);
        [
            Action::None,
            action(card.accept, Action::AcceptUpdate),
            action(card.leave, Action::LeaveUpdate),
        ]
    }

    pub fn card(&self) -> Card {
        let version = |u: &Update| format!("Version {}", plain(&u.version));
        let card = |title: String, text: &str, accept, leave| Card {
            title,
            text: plain(text),
            progress: None,
            accept,
            leave,
        };
        match &self.state {
            State::Idle | State::Checking | State::Current | State::Unreachable => {
                card(String::new(), "", None, None)
            }
            State::Available(u) => {
                let notes = u.notes.trim();
                let notes = if notes.is_empty() {
                    "A new version is ready."
                } else {
                    notes
                };
                let end = if self.during_run {
                    "\nUpdating ends this run."
                } else {
                    ""
                };
                let text = format!("You have version {VERSION}.{end}\n{notes}");
                card(version(u), &text, Some("UPDATE"), Some("NOT NOW"))
            }
            State::Permission(_) => card(
                "Allow updates".into(),
                "Android needs your permission before this game can update itself. \
                 Turn on \"Allow from this source\", then come back.",
                Some("OPEN SETTINGS"),
                Some("NOT NOW"),
            ),
            State::Downloading { update, done } => Card {
                progress: Some((*done, update.size)),
                ..card(
                    version(update),
                    "Downloading. The game closes to finish. Open it again to play.",
                    None,
                    Some("CANCEL"),
                )
            },
            State::Installing(u) => card(
                version(u),
                "Installing. The game will close by itself. Open it again to play.",
                None,
                None,
            ),
            State::Confirming(u) => card(
                version(u),
                "Android is asking you to confirm. The game closes when it is done. \
                 Open it again to play.",
                Some("ASK AGAIN"),
                Some("NOT NOW"),
            ),
            State::Failed(_, reason) => card(
                "Not updated".into(),
                match reason {
                    Reason::Network => "The download stopped.\nCheck your connection.",
                    Reason::Storage => "There is not enough free space on this device.",
                    Reason::Damaged => "The download arrived damaged.",
                    Reason::Rejected => "The download is not a newer version of this game.",
                    Reason::Blocked => "This device does not allow the update.",
                    Reason::Incompatible => "This device cannot run the new version.",
                    Reason::System => "Android could not install the update.",
                },
                Some("TRY AGAIN"),
                Some("NOT NOW"),
            ),
        }
    }
}

#[cfg(test)]
mod tests;
