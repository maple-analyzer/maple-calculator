//! The question form the calculators share: ask the steps once, show the result, then
//! 입력값 수정 / 처음부터 다시 입력 / 종료.
//!
//! An app describes its questions as [`Step`]s over its own answer type `V` and prints its
//! result in a [`Screen`]; [`run`] is the whole session.
//!
//! List questions: j/k move, l or Enter answers, h goes back. Typed questions: Enter answers,
//! Esc goes back.

use std::collections::HashMap;
use std::io;

use crate::prompt::{self, Answer};
use crate::table::{Cell, grid, width};
use crate::theme::{NOTE, paint};

/// The answers so far, by step key.
pub type Answers<V> = HashMap<&'static str, V>;
/// A list question's choices: (label shown, value stored).
pub type Options<V> = Vec<(String, V)>;

/// Asks a typed step: (padded message, answers, the step's key, erase) -> the prompt's answer.
pub type Ask<V> = fn(&str, &Answers<V>, &'static str, bool) -> io::Result<Answer<V>>;
/// Whether a step applies, given the answers before it and the step's own key.
pub type Asked<V> = fn(&Answers<V>, &'static str) -> bool;

pub enum Input<V> {
    /// A list. `preselected` is pointed at until the step has an answer.
    Select { options: fn(&Answers<V>) -> Options<V>, preselected: Option<V> },
    /// A typed value, asked with one of the app's own prompts.
    Typed {
        ask: Ask<V>,
        /// The answer as the edit list shows it, given the answers and the step's key.
        label: fn(&Answers<V>, &'static str) -> String,
    },
}

pub struct Step<V> {
    pub key: &'static str,
    pub message: String,
    pub asked: Asked<V>,
    pub input: Input<V>,
}

impl<V> Step<V> {
    /// A step that is always asked.
    pub fn new(key: &'static str, message: impl Into<String>, input: Input<V>) -> Self {
        Self { key, message: message.into(), asked: |_, _| true, input }
    }

    /// Ask the step only when `asked` says so.
    pub fn when(mut self, asked: Asked<V>) -> Self {
        self.asked = asked;
        self
    }

    fn applies(&self, answers: &Answers<V>) -> bool {
        (self.asked)(answers, self.key)
    }
}

pub struct Form<V> {
    pub steps: Vec<Step<V>>,
    /// Key of the step the edit list points at first: the one that changes most often.
    pub focus: &'static str,
}

/// What the edit list holds: a step (index into `steps`) to change, or the 계산 row.
#[derive(Clone, Copy, PartialEq)]
enum EditRow {
    Step(usize),
    Compute,
}

impl<V: Copy + PartialEq> Form<V> {
    /// Widest step message, so answered lines line their values up like a result header.
    fn label_width(&self) -> usize {
        self.steps.iter().map(|step| width(&step.message)).max().unwrap_or(0)
    }

    /// Ask one step with its current answer preselected; `Back` on h/Esc.
    fn ask(&self, step: &Step<V>, answers: &Answers<V>, erase: bool, back: bool) -> io::Result<Answer<V>> {
        let pad = self.label_width().saturating_sub(width(&step.message));
        let message = format!("{}{}", step.message, " ".repeat(pad));
        match &step.input {
            Input::Typed { ask, .. } => ask(&message, answers, step.key, erase),
            Input::Select { options, preselected } => {
                let options = options(answers);
                let wanted = answers.get(step.key).copied().or(*preselected);
                let default = options.iter().position(|(_, value)| Some(*value) == wanted).unwrap_or(0);
                prompt::select(&message, &options, default, erase, back)
            }
        }
    }

    /// Whether the step's answer is one it could give now. An earlier answer can take a
    /// choice away (6 failures, then successes raised to 4 on 8 slots).
    fn answered(&self, step: &Step<V>, answers: &Answers<V>) -> bool {
        let Some(value) = answers.get(step.key) else {
            return false;
        };
        match &step.input {
            Input::Typed { .. } => true,
            Input::Select { options, .. } => options(answers).iter().any(|(_, option)| option == value),
        }
    }

    fn answer_label(&self, step: &Step<V>, answers: &Answers<V>) -> String {
        match &step.input {
            Input::Typed { label, .. } => label(answers, step.key),
            Input::Select { options, .. } => {
                let value = answers.get(step.key);
                options(answers).into_iter().find(|(_, v)| Some(v) == value).map(|(label, _)| label).unwrap_or_default()
            }
        }
    }

    /// Ask the steps that apply, in order, filling `answers`. Earlier answers become the
    /// defaults.
    pub fn fill(&self, answers: &mut Answers<V>) -> io::Result<()> {
        let mut asked: Vec<usize> = Vec::new(); // the steps answered so far, for going back
        let mut index = 0;
        while index < self.steps.len() {
            let step = &self.steps[index];
            if !step.applies(answers) {
                index += 1;
                continue;
            }
            match self.ask(step, answers, false, !asked.is_empty())? {
                Answer::Back => {
                    // Esc on a typed first question has nowhere to go back to: ask it again.
                    if let Some(previous) = asked.pop() {
                        prompt::erase_previous_line()?;
                        index = previous;
                    }
                }
                Answer::Value(value) => {
                    answers.insert(step.key, value);
                    asked.push(index);
                    index += 1;
                }
            }
        }
        Ok(())
    }

    /// Show every answer that applies; pick one to change, then 계산.
    ///
    /// Returns true on 계산. h on the list cancels: every change made here is undone.
    /// Prompts erase themselves, so the result above stays clean.
    pub fn edit(&self, answers: &mut Answers<V>) -> io::Result<bool> {
        let original = answers.clone();
        let mut last = self.steps.iter().position(|step| step.key == self.focus).map(EditRow::Step);
        loop {
            let shown: Vec<usize> = (0..self.steps.len()).filter(|&i| self.steps[i].applies(answers)).collect();
            let cells: Vec<_> = shown
                .iter()
                .map(|&i| {
                    let step = &self.steps[i];
                    (Cell::bare(step.message.clone()), Cell::bare(self.answer_label(step, answers)))
                })
                .collect();
            let mut rows: Vec<(String, EditRow)> =
                grid(&cells).into_iter().zip(shown.iter().map(|&i| EditRow::Step(i))).collect();
            rows.push(("계산".into(), EditRow::Compute));
            // The focus step may not apply (no weight set, so no target): point at 계산.
            let default = rows.iter().position(|(_, row)| Some(*row) == last).unwrap_or(rows.len() - 1);

            let picked = match prompt::select("입력값 수정 (h: 취소)", &rows, default, true, true)? {
                Answer::Value(EditRow::Compute) => return Ok(true),
                Answer::Back => {
                    *answers = original;
                    return Ok(false);
                }
                Answer::Value(EditRow::Step(index)) => index,
            };
            last = Some(EditRow::Step(picked));
            let step = &self.steps[picked];
            if let Answer::Value(value) = self.ask(step, answers, true, true)? {
                answers.insert(step.key, value);
            }
            // A changed answer can bring in a step that was never asked (무기 -> its attack
            // tier) or invalidate a later answer. Ask those until every applying step fits.
            for later in &self.steps {
                while later.applies(answers) && !self.answered(later, answers) {
                    if let Answer::Value(value) = self.ask(later, answers, true, true)? {
                        answers.insert(later.key, value);
                    }
                }
            }
        }
    }
}

/// What an app shows once the form is filled.
pub trait Screen<V> {
    /// Print the result for these answers. Called after the screen is cleared.
    fn show(&mut self, answers: &Answers<V>);

    /// Labels of the app's own menu items, listed after 입력값 수정.
    fn actions(&self) -> Vec<String> {
        Vec::new()
    }

    /// Run the app's menu item `index` on the result last shown; the returned line is
    /// printed as a note and the menu stays open.
    fn act(&mut self, _index: usize) -> String {
        String::new()
    }
}

#[derive(Clone, Copy)]
enum Next {
    Edit,
    Action(usize),
    Restart,
    Quit,
}

fn session<V: Copy + PartialEq>(form: &Form<V>, screen: &mut impl Screen<V>) -> io::Result<()> {
    let mut answers = Answers::new(); // h/Esc reuses answers; a restart begins empty
    form.fill(&mut answers)?;
    loop {
        prompt::clear_screen()?; // only the latest result stays on screen
        screen.show(&answers);
        println!();

        let mut menu = vec![("입력값 수정".to_string(), Next::Edit)];
        menu.extend(screen.actions().into_iter().enumerate().map(|(index, label)| (label, Next::Action(index))));
        menu.push(("처음부터 다시 입력".to_string(), Next::Restart));
        menu.push(("종료".to_string(), Next::Quit));
        loop {
            let Answer::Value(choice) = prompt::select("다음", &menu, 0, true, false)? else {
                continue; // h is disabled here, so this never happens
            };
            match choice {
                Next::Quit => return Ok(()),
                Next::Action(index) => println!("{}", paint(&screen.act(index), NOTE)),
                Next::Restart => {
                    prompt::clear_screen()?;
                    answers.clear();
                    form.fill(&mut answers)?;
                    break;
                }
                Next::Edit => {
                    if form.edit(&mut answers)? {
                        break;
                    }
                    // a cancelled edit: keep the current result and ask again
                }
            }
        }
    }
}

/// The whole session. Ctrl+C ends it quietly.
pub fn run<V: Copy + PartialEq>(form: &Form<V>, screen: &mut impl Screen<V>) -> io::Result<()> {
    match session(form, screen) {
        Err(err) if prompt::is_interrupt(&err) => {
            println!("{}", paint("종료", NOTE));
            Ok(())
        }
        result => result,
    }
}
