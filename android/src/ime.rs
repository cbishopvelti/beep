//! What the phone's keyboard types, as egui events.
//!
//! As blink's. eframe on a NativeActivity can't bring the keyboard up for a
//! field, or ask for the number pad, and only gets key presses from it: a
//! whole word at once (a suggestion, a swipe) has nowhere to go.
//! `TextInputStub.java` gives the keyboard a text box to talk to and hands
//! each thing it does to [`push`]. The UI turns them into egui events at the
//! start of each frame ([`drain`]) and says at the end of it which field has
//! focus ([`focused`]), so the keyboard starts afresh on another field.
//!
//! A word the keyboard is still working on (composing) is put in the field
//! selected, as an `Ime::Preedit`, so the next guess replaces it.

use egui::{Event, ImeEvent, Key, Modifiers};
use std::sync::Mutex;
use std::sync::atomic::{AtomicI32, Ordering};

/// What the keyboard did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Input {
    /// The word being worked on is now this (empty clears it).
    Compose(String),
    /// Type this, in place of the word being worked on.
    Commit(String),
    /// Delete this many characters before and after the cursor.
    Delete { before: usize, after: usize },
    /// Work on the `text` that ends `back` characters before the cursor
    /// again (as when backspacing into the last word).
    Recompose { back: usize, text: String },
    /// A key: an Android key code.
    Key(i32),
}

struct State {
    queue: Vec<Input>,
    /// The word in the field as an `Ime::Preedit`, if any.
    composing: Option<String>,
    focus: Option<egui::Id>,
    /// The fields that take a number ([`number`]), and whether it can have
    /// a decimal point ([`decimal`]).
    numbers: Vec<(egui::Id, bool)>,
    ctx: Option<egui::Context>,
}

/// What a field holds, which picks the keyboard for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    /// Words: suggestions and autocorrect.
    Text,
    /// A whole number: the number pad, with a Done key.
    Number,
    /// A number with a decimal point: the number pad with its point.
    Decimal,
}

impl Field {
    /// How `TextInputStub.restart` takes it.
    pub fn as_int(self) -> i32 {
        match self {
            Field::Text => 0,
            Field::Number => 1,
            Field::Decimal => 2,
        }
    }
}

static STATE: Mutex<State> = Mutex::new(State {
    queue: Vec::new(),
    composing: None,
    focus: None,
    numbers: Vec::new(),
    ctx: None,
});
/// Bumped each time the keyboard starts afresh; input from before is dropped.
static GENERATION: AtomicI32 = AtomicI32::new(0);

fn state() -> std::sync::MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

/// The keyboard did something (on Android's UI thread).
pub fn push(generation: i32, input: Input) {
    if generation != GENERATION.load(Ordering::SeqCst) {
        return;
    }
    let mut s = state();
    s.queue.push(input);
    if let Some(ctx) = &s.ctx {
        ctx.request_repaint();
    }
}

/// Adds what the keyboard did since the last frame to `events`.
pub fn drain(ctx: &egui::Context, events: &mut Vec<Event>) {
    let mut s = state();
    if s.ctx.is_none() {
        s.ctx = Some(ctx.clone());
    }
    let inputs = std::mem::take(&mut s.queue);
    for input in inputs {
        translate(&mut s.composing, input, events);
    }
}

/// The field `id` takes a whole number (see [`Field::Number`]): said each
/// frame it's drawn, before [`focused`].
pub fn number(id: egui::Id) {
    let mut s = state();
    if !s.numbers.contains(&(id, false)) {
        s.numbers.push((id, false));
    }
}

/// The field `id` takes a number with a decimal point (see
/// [`Field::Decimal`]): said each frame it's drawn, before [`focused`].
pub fn decimal(id: egui::Id) {
    let mut s = state();
    if !s.numbers.contains(&(id, true)) {
        s.numbers.push((id, true));
    }
}

/// Whether the keyboard is still working on a word in the field.
pub fn composing() -> bool {
    state().composing.as_deref().is_some_and(|w| !w.is_empty())
}

/// Called at the end of each frame with the field that has focus. Returns
/// the keyboard's new generation and what the field holds when it should
/// start afresh: on a new field, or a tap in this one (the cursor may have
/// moved, so what the keyboard knows of the text is stale).
pub fn focused(focus: Option<egui::Id>, tapped: bool) -> Option<(i32, Field)> {
    let mut s = state();
    if s.focus == focus && !(tapped && focus.is_some()) {
        return None;
    }
    s.focus = focus;
    s.composing = None;
    s.queue.clear();
    let field = field(&s.numbers, focus);
    Some((GENERATION.fetch_add(1, Ordering::SeqCst) + 1, field))
}

/// What the field `focus` holds, of the `numbers` and the rest.
fn field(numbers: &[(egui::Id, bool)], focus: Option<egui::Id>) -> Field {
    match focus.and_then(|f| numbers.iter().find(|(id, _)| *id == f)) {
        Some((_, true)) => Field::Decimal,
        Some((_, false)) => Field::Number,
        None => Field::Text,
    }
}

/// How far the keyboard reaches up from the bottom of the screen, in
/// pixels (from `TextInputStub`, on Android's UI thread).
static KEYBOARD_PX: Mutex<f32> = Mutex::new(0.0);

pub fn set_keyboard_px(px: f32) {
    let old = std::mem::replace(
        &mut *KEYBOARD_PX.lock().unwrap_or_else(|e| e.into_inner()),
        px,
    );
    if old == px {
        return;
    }
    if let Some(ctx) = &state().ctx {
        ctx.request_repaint();
    }
}

/// How much of the screen the keyboard covers, from the bottom, in pixels:
/// 0 while it's hidden (and on the desktop).
pub fn keyboard_px() -> f32 {
    *KEYBOARD_PX.lock().unwrap_or_else(|e| e.into_inner())
}

fn key(events: &mut Vec<Event>, key: Key, modifiers: Modifiers) {
    for pressed in [true, false] {
        events.push(Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers,
        });
    }
}

fn keys(events: &mut Vec<Event>, k: Key, modifiers: Modifiers, n: usize) {
    for _ in 0..n {
        key(events, k, modifiers);
    }
}

/// Leaves the word being worked on in the field as typed.
fn finish(composing: &mut Option<String>, events: &mut Vec<Event>) {
    if let Some(word) = composing.take() {
        events.push(Event::Ime(ImeEvent::Preedit(String::new())));
        if !word.is_empty() {
            events.push(Event::Text(word));
        }
    }
}

/// One thing the keyboard did, as egui events.
pub fn translate(composing: &mut Option<String>, input: Input, events: &mut Vec<Event>) {
    match input {
        Input::Compose(word) => {
            events.push(Event::Ime(ImeEvent::Preedit(word.clone())));
            *composing = Some(word);
        }
        Input::Commit(text) => {
            if composing.take().is_some() {
                events.push(Event::Ime(ImeEvent::Preedit(String::new())));
            }
            for (i, line) in text.split('\n').enumerate() {
                if i > 0 {
                    key(events, Key::Enter, Modifiers::NONE);
                }
                if !line.is_empty() {
                    events.push(Event::Text(line.to_owned()));
                }
            }
        }
        Input::Delete { before, after } => {
            finish(composing, events);
            keys(events, Key::Backspace, Modifiers::NONE, before);
            keys(events, Key::Delete, Modifiers::NONE, after);
        }
        Input::Recompose { back, text } => {
            finish(composing, events);
            keys(events, Key::ArrowLeft, Modifiers::NONE, back);
            keys(
                events,
                Key::ArrowLeft,
                Modifiers::SHIFT,
                text.chars().count(),
            );
            *composing = Some(text);
        }
        Input::Key(code) => {
            finish(composing, events);
            let k = match code {
                19 => Key::ArrowUp,
                20 => Key::ArrowDown,
                21 => Key::ArrowLeft,
                22 => Key::ArrowRight,
                66 => Key::Enter,
                67 => Key::Backspace,
                112 => Key::Delete,
                122 => Key::Home,
                123 => Key::End,
                _ => return,
            };
            key(events, k, Modifiers::NONE);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs `inputs` through a single-line TextEdit holding `text`, with the
    /// cursor at the end, and returns the text after.
    fn typed(text: &str, inputs: Vec<Input>) -> String {
        let ctx = egui::Context::default();
        let mut text = text.to_owned();
        let id = egui::Id::new("field");
        let frame = |events: Vec<Event>, text: &mut String| {
            let input = egui::RawInput {
                events,
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let r = ui.add(egui::TextEdit::singleline(text).id(id));
                    r.request_focus();
                });
            });
        };
        frame(vec![], &mut text);
        // Put the cursor at the end, as a tap at the end of the field would.
        frame(
            vec![Event::Key {
                key: Key::End,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }],
            &mut text,
        );
        let mut composing = None;
        for input in inputs {
            let mut events = Vec::new();
            translate(&mut composing, input, &mut events);
            frame(events, &mut text);
        }
        text
    }

    fn compose(s: &str) -> Input {
        Input::Compose(s.into())
    }

    fn commit(s: &str) -> Input {
        Input::Commit(s.into())
    }

    #[test]
    fn a_swiped_word_is_typed() {
        // What a swipe keyboard does: the word, then (on the next swipe or
        // space) the word for good, then the next one.
        let out = typed(
            "",
            vec![
                compose("hello"),
                commit("hello"),
                commit(" "),
                compose("world"),
            ],
        );
        assert_eq!(out, "hello world");
    }

    #[test]
    fn a_word_typed_letter_by_letter_replaces_each_guess() {
        let out = typed(
            "Buy ",
            vec![
                compose("m"),
                compose("mi"),
                compose("mil"),
                compose("milk"),
                commit("milk "),
            ],
        );
        assert_eq!(out, "Buy milk ");
    }

    #[test]
    fn a_suggestion_replaces_the_word() {
        let out = typed("", vec![compose("teh"), commit("the")]);
        assert_eq!(out, "the");
    }

    #[test]
    fn keys_and_deletes_leave_the_word() {
        let out = typed(
            "",
            vec![compose("cat"), Input::Key(67), Input::Key(67), commit("ow")],
        );
        assert_eq!(out, "cow");
        let out = typed(
            "one two",
            vec![Input::Delete {
                before: 4,
                after: 0,
            }],
        );
        assert_eq!(out, "one");
    }

    #[test]
    fn backspacing_into_a_word_works_on_it_again() {
        // "hello |": the keyboard takes "hello" up again, then shortens it.
        let out = typed(
            "say hello ",
            vec![
                Input::Recompose {
                    back: 1,
                    text: "hello".into(),
                },
                compose("hell"),
                commit("help"),
            ],
        );
        assert_eq!(out, "say help ");
    }

    #[test]
    fn digits_from_the_number_pad_are_typed() {
        // The pad types a digit at a time, as keys or as text.
        let out = typed("1", vec![commit("8"), Input::Key(67), commit("9")]);
        assert_eq!(out, "19");
        let out = typed("", vec![commit("1"), commit("85")]);
        assert_eq!(out, "185");
    }

    #[test]
    fn a_number_field_gets_the_number_pad() {
        let id = egui::Id::new("number");
        let point = egui::Id::new("incline");
        let numbers = [(id, false), (point, true)];
        assert_eq!(field(&numbers, Some(id)), Field::Number);
        assert_eq!(field(&numbers, Some(point)), Field::Decimal);
        assert_eq!(field(&numbers, Some(egui::Id::new("words"))), Field::Text);
        assert_eq!(field(&numbers, None), Field::Text);
    }

    #[test]
    fn input_from_before_a_restart_is_dropped() {
        let (generation, _) = focused(Some(egui::Id::new("a")), false).unwrap();
        push(generation - 1, commit("stale"));
        push(generation, commit("fresh"));
        let mut events = Vec::new();
        drain(&egui::Context::default(), &mut events);
        assert_eq!(events, vec![Event::Text("fresh".into())]);
        assert_eq!(focused(Some(egui::Id::new("a")), false), None);
        assert!(focused(Some(egui::Id::new("a")), true).is_some());
    }
}
