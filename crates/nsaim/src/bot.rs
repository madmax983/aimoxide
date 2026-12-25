//! Asking the bot: `aimbot::reply` in Tcl, answered with human delays.

use std::collections::HashMap;
use std::convert::Infallible;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use aim_core::{ImText, NameKey, ScreenName, Style, TypingState};
use ns_core::log::Severity;
use ns_script::Interp;
use nsd::ConnRef;
use tokio::sync::oneshot;

use crate::app::App;
use crate::live::Live;

const PROC: &str = "aimbot::reply";
const APOLOGY: &str = "Sorry, my claws are tangled. Try me again in a minute.";

/// How long the bot reads before it starts to type.
const READING: Duration = Duration::from_millis(400);

/// How long it reads and types while more questions are waiting.  Together
/// less than the second between two IMs that the rate limit allows, so that it
/// catches up.
const HURRIED: (Duration, Duration) = (Duration::from_millis(100), Duration::from_millis(400));

/// An IM to the bot that has been accepted.
pub(crate) struct Question {
    pub(crate) from: ScreenName,
    pub(crate) text: ImText,
    /// Taken before the sender learns that the IM was accepted.  The next one
    /// is handled by another thread, whose script may be done sooner.
    pub(crate) turn: Turn,
}

/// Gets the bot's answer on this connection's thread, and leaves the delivery
/// to a task.
pub(crate) fn ask(app: &App, conn: &ConnRef, question: Question) {
    let answer = conn
        .interp()
        .map_err(|_| "no interpreter".to_owned())
        .and_then(|interp| evaluate(&**interp, &question));
    let answer = answer.unwrap_or_else(|problem| {
        app.log(Severity::Error, &format!("{PROC}: {problem}"));
        APOLOGY.to_owned()
    });
    let live = Arc::clone(&app.live);
    let to = question.from.key().clone();
    let text = ImText::clipped(&answer);
    app.runtime.spawn(deliver(live, to, question.turn, text));
}

/// Runs the script.  The person's text is a word, never a script.
fn evaluate(interp: &dyn Interp, question: &Question) -> Result<String, String> {
    if !interp.command_exists(PROC) {
        return Err("no such procedure".to_owned());
    }
    interp
        .eval_words(&[PROC, question.from.as_str(), question.text.as_str()])
        .map_err(|e| format!("script error{}", frames(interp, e.detail())))
}

/// Where a script failed, for the log.  The error message itself can quote
/// what the person wrote, and messages are not logged.  Hence only lines of
/// the trace that name an existing procedure.
fn frames(interp: &dyn Interp, trace: &str) -> String {
    trace
        .lines()
        .filter_map(|line| {
            let rest = line.trim().strip_prefix("(procedure \"")?;
            let (name, rest) = rest.split_once("\" line ")?;
            let line: u32 = rest.strip_suffix(')')?.parse().ok()?;
            interp
                .command_exists(name)
                .then(|| format!(", {name} line {line}"))
        })
        .collect()
}

/// Types and sends an answer, if there is one, when its turn has come.
async fn deliver(live: Arc<Live>, to: NameKey, mut turn: Turn, text: Option<ImText>) {
    let hurried = turn.come().await;
    let Some(text) = text else { return };
    let (reading, typing) = if hurried {
        HURRIED
    } else {
        (READING, time_to_type(&text))
    };
    tokio::time::sleep(reading).await;
    if !live.with(|hub, _| hub.bot_typing(&to, TypingState::Typing)) {
        return;
    }
    tokio::time::sleep(typing).await;
    live.with(|hub, now| {
        hub.bot_typing(&to, TypingState::Stopped);
        hub.bot_reply(&to, text, Style::default(), now);
    });
}

fn time_to_type(text: &ImText) -> Duration {
    let length = u64::try_from(text.as_str().len()).unwrap_or(u64::MAX);
    Duration::from_millis(length.saturating_mul(10).clamp(600, 1_500))
}

/// The last turn that each person has been given, so that the bot answers in
/// the order of the questions.
#[derive(Default)]
pub(crate) struct Queue(Mutex<HashMap<NameKey, oneshot::Receiver<Infallible>>>);

/// A place in someone's queue.  Dropping it lets the next one come, whatever
/// became of this one.
pub(crate) struct Turn {
    before: Option<oneshot::Receiver<Infallible>>,
    _done: oneshot::Sender<Infallible>,
}

impl Turn {
    /// Waits until the one before is over.  Returns whether it still ran.
    async fn come(&mut self) -> bool {
        let Some(mut before) = self.before.take() else {
            return false;
        };
        let runs = is_running(&mut before);
        if runs {
            // Nothing is ever sent: this ends when the sender is dropped.
            let _ = before.await;
        }
        runs
    }
}

fn is_running(turn: &mut oneshot::Receiver<Infallible>) -> bool {
    matches!(turn.try_recv(), Err(oneshot::error::TryRecvError::Empty))
}

impl Queue {
    fn lock(&self) -> MutexGuard<'_, HashMap<NameKey, oneshot::Receiver<Infallible>>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The next place in the queue of this person.
    pub(crate) fn turn(&self, of: &NameKey) -> Turn {
        let (done, over) = oneshot::channel();
        Turn {
            before: self.lock().insert(of.clone(), over),
            _done: done,
        }
    }

    /// Forgets the people the bot is done with.
    pub(crate) fn prune(&self) {
        self.lock().retain(|_, turn| is_running(turn));
    }
}

#[cfg(test)]
mod tests;
