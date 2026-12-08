//! Interactive front end (docs/tui.md): the goal once, then any lock state -> what is left to
//! pay and what to lock when a target shows.
//!
//! Every step clears the screen and redraws it with the goal box on top, so answered
//! questions do not pile up. j/k move, l or Enter answers, h goes back.

use std::io;

use crate::display::{
    self, Mark, SetupView, board_box, choice_blocks, dotted, grade_text, progress_box, setup_box, single_hit_table,
    summary,
};
use ability::chart::Chart;
use ability::config::{self, CURRENCY_NAMES, MAX_RATE};
use ability::format;
use ability::guide::{self, Goal, Session};
use ability::strategy::State;
use maple_tui::prompt::{self, Answer};
use maple_tui::theme::{NOTE, PEACH, Style, TEXT, paint};

fn print_lines(lines: impl IntoIterator<Item = String>) {
    for line in lines {
        println!("{line}");
    }
}

fn notice(text: &Option<String>) {
    if let Some(text) = text {
        println!("{}", paint(text, Style::bold(PEACH)));
    }
}

/// Clear, then the goal box and an optional notice.
fn redraw(view: &SetupView, message: &Option<String>) -> io::Result<()> {
    prompt::clear_screen()?;
    print_lines(setup_box(view));
    notice(message);
    Ok(())
}

// --- Setup -------------------------------------------------------------------------------

/// The setup questions after the grades. `setup` starts at the last one asked when the player
/// backs out of the board.
const EVENT_STEP: usize = usize::MAX - 1;
/// The exchange rate, asked only when the reset charges more than one currency.
const RATE_STEP: usize = usize::MAX;

/// Targets, a grade per target, the event, then the exchange rate if the reset type charges
/// several currencies. Earlier answers are the defaults. Starts at the last question when
/// `at_end`. A target that rolls only one of the grades gets it at
/// once, without a question.
fn setup(chart: &Chart, prev: Option<&Goal>, at_end: bool) -> io::Result<Session> {
    let count = chart.line_grade.len();
    let items: Vec<(String, usize)> =
        guide::target_choices(chart).into_iter().map(|o| (chart.names[o].clone(), o)).collect();
    let mut targets: Vec<usize> = prev.map(|g| g.targets.clone()).unwrap_or_default();
    let mut chosen: Vec<Option<&'static str>> =
        prev.map(|g| g.grades.iter().map(|m| Some(*m)).collect()).unwrap_or_default();
    let mut event = prev.map(|g| g.event);
    let mut rates: Vec<(&'static str, f64)> = prev.map(|g| g.rates.clone()).unwrap_or_default();
    let mut step = match prev {
        Some(goal) if at_end => {
            if guide::rate_currencies(goal.reset_type()).is_empty() {
                EVENT_STEP
            } else {
                RATE_STEP
            }
        }
        _ => 0,
    };
    let mut forward = true; // which way a skipped grade question moves
    let mut message: Option<String> = None;
    loop {
        if step >= EVENT_STEP {
            // every grade known: put the goal in its final order (Goal::ordered), so the box
            // and the grade questions h goes back to share one order
            let goal = goal_of(&targets, &chosen, false, &[]).ordered(chart);
            targets = goal.targets;
            chosen = goal.grades.into_iter().map(Some).collect();
        }
        let answered = if step >= EVENT_STEP { count } else { step.saturating_sub(1) };
        let view = SetupView {
            targets: if step == 0 {
                Vec::new()
            } else {
                targets
                    .iter()
                    .enumerate()
                    .map(|(i, &o)| {
                        let known = i < answered || guide::grade_choices(chart, o).len() == 1;
                        (chart.names[o].clone(), chosen[i].filter(|_| known))
                    })
                    .collect()
            },
            reset_type: (step >= EVENT_STEP).then(|| goal_of(&targets, &chosen, false, &[]).reset_type()),
            event: event.filter(|_| step == RATE_STEP),
            rates: Vec::new(),
        };

        if step == 0 {
            redraw(&view, &message)?;
            message = None;
            let picked: Vec<usize> = targets.iter().filter_map(|o| items.iter().position(|(_, x)| x == o)).collect();
            let Answer::Value(new) =
                prompt::multi_select(&format!("목표 옵션 {count}개를 고르세요"), &items, count, &picked, false)?
            else {
                continue;
            };
            // targets that stay keep their grades; new ones are asked
            chosen = new
                .iter()
                .map(|o| targets.iter().position(|t| t == o).and_then(|i| chosen.get(i).copied().flatten()))
                .collect();
            targets = new;
            chosen.resize(count, None);
            for (i, &o) in targets.iter().enumerate() {
                if let [only] = guide::grade_choices(chart, o)[..] {
                    chosen[i] = Some(only);
                }
            }
            step = 1;
            forward = true;
        } else if (1..=count).contains(&step) {
            let i = step - 1;
            let offered = guide::grade_choices(chart, targets[i]);
            if offered.len() == 1 {
                step = if forward { next_step(step, count) } else { step - 1 };
                continue;
            }
            redraw(&view, &message)?;
            message = None;
            let options: Vec<(String, &'static str)> = offered.iter().map(|g| (grade_text(g), *g)).collect();
            let default = chosen[i].and_then(|m| offered.iter().position(|g| *g == m)).unwrap_or(0);
            let question = format!("{}: 등급은?", chart.names[targets[i]]);
            match prompt::select(&question, &options, default, true, true)? {
                Answer::Value(grade) => {
                    chosen[i] = Some(grade);
                    step = next_step(step, count);
                    forward = true;
                }
                Answer::Back => {
                    step -= 1;
                    forward = false;
                }
            }
        } else if step == EVENT_STEP {
            redraw(&view, &message)?;
            message = None;
            let labels = dotted(&[
                ("예".to_string(), Some("반값 가격".to_string())),
                ("아니요".to_string(), Some("정가".to_string())),
            ]);
            let options: Vec<(String, bool)> = labels.into_iter().zip([true, false]).collect();
            let default = usize::from(event == Some(false));
            match prompt::select("반값 이벤트 기간인가요?", &options, default, true, true)? {
                Answer::Back => {
                    step = count;
                    forward = false;
                }
                Answer::Value(on) => {
                    event = Some(on);
                    if guide::rate_currencies(goal_of(&targets, &chosen, on, &[]).reset_type()).is_empty() {
                        rates.clear();
                        match finish(chart, &targets, &chosen, on, &rates) {
                            Ok(session) => return Ok(session),
                            Err(back) => (step, message) = (back, Some(UNSOLVABLE.into())),
                        }
                    } else {
                        step = RATE_STEP;
                    }
                }
            }
        } else {
            redraw(&view, &message)?;
            message = None;
            let on = event.expect("asked before the rate");
            let wanted = guide::rate_currencies(goal_of(&targets, &chosen, on, &[]).reset_type());
            let mut answers = Vec::new();
            let mut backed = false;
            for (currency, default_value) in wanted {
                let current = rates.iter().find(|(c, _)| *c == currency).map_or(default_value, |(_, v)| *v);
                let question = format!(
                    "추천을 고를 때 {} 1만을 몇 만 {}로 칠까요?",
                    config::lookup(&CURRENCY_NAMES, currency),
                    config::lookup(&CURRENCY_NAMES, Chart::base_currency())
                );
                match prompt::number(&question, current.round() as usize, MAX_RATE, "", true)? {
                    Answer::Value(value) => answers.push((currency, value as f64)),
                    Answer::Back => {
                        backed = true;
                        break;
                    }
                }
            }
            if backed {
                step = EVENT_STEP;
                continue;
            }
            rates = answers;
            match finish(chart, &targets, &chosen, on, &rates) {
                Ok(session) => return Ok(session),
                Err(back) => (step, message) = (back, Some(UNSOLVABLE.into())),
            }
        }
    }
}

const UNSOLVABLE: &str = "이 등급 조합으로는 세 옵션을 한 어빌리티에 모두 띄울 수 없어요. 다시 골라 주세요.";

/// Solve the goal (already in its final order, see the top of `setup`'s loop), or, if it
/// cannot be completed, the step to go back to.
fn finish(
    chart: &Chart,
    targets: &[usize],
    chosen: &[Option<&'static str>],
    event: bool,
    rates: &[(&'static str, f64)],
) -> Result<Session, usize> {
    Session::new(goal_of(targets, chosen, event, rates))
        .ok_or_else(|| usize::from(targets.iter().any(|&o| guide::grade_choices(chart, o).len() > 1)))
}

fn next_step(step: usize, count: usize) -> usize {
    if step >= count { EVENT_STEP } else { step + 1 }
}

fn goal_of(targets: &[usize], chosen: &[Option<&'static str>], event: bool, rates: &[(&'static str, f64)]) -> Goal {
    Goal { targets: targets.to_vec(), grades: chosen.iter().flatten().copied().collect(), event, rates: rates.to_vec() }
}

// --- The board ---------------------------------------------------------------------------

/// The current locks, one line at a time; `None` on h from the first line. `current`
/// preselects each line's answer.
fn ask_state(session: &Session, current: Option<&State>, mut message: Option<String>) -> io::Result<Option<State>> {
    let lines = session.lines();
    let view = display::session_view(session);
    let mut picks: Vec<Option<usize>> = Vec::new();
    let mut memory: Vec<Option<Option<usize>>> = vec![None; lines.len()]; // last answer per line, kept across h
    loop {
        if picks.len() == lines.len() {
            let s = State::new(lines.iter().zip(&picks).filter_map(|(&l, t)| t.map(|t| (l, t))));
            if !session.problem.terminal(&s) {
                return Ok(Some(s));
            }
            message = Some("이미 완성된 상태예요.".into());
            picks.pop();
        }
        redraw(&view, &message)?;
        message = None;
        let marks: Vec<(usize, Mark)> = lines
            .iter()
            .enumerate()
            .map(|(i, &line)| (line, answer_mark(picks.get(i).copied(), i == picks.len(), NOT_LOCKED)))
            .collect();
        print_lines(progress_box(session, &marks, "현재 잠금"));

        let line = lines[picks.len()];
        let options = target_options(session, NOT_LOCKED, session.fitting(line, |t| !picks.contains(&Some(t))));
        let earlier = memory[picks.len()].unwrap_or_else(|| current.and_then(|s| s.on_line(line)));
        let default = options.iter().position(|(_, t)| *t == earlier).unwrap_or(0);
        match prompt::select(&format!("{line}번 줄에 잠근 옵션은?"), &options, default, true, true)? {
            Answer::Value(t) => {
                memory[picks.len()] = Some(t);
                picks.push(t);
            }
            Answer::Back if picks.is_empty() => return Ok(None),
            Answer::Back => {
                picks.pop();
            }
        }
    }
}

const NOT_LOCKED: &str = "잠그지 않음";
const NOT_SHOWN: &str = "목표 옵션이 아님";

/// A line's mark on a board being filled in: its answer, or whether it is being asked.
fn answer_mark(answer: Option<Option<usize>>, asking: bool, nothing: &'static str) -> Mark {
    match answer {
        Some(Some(t)) => Mark::Target(t),
        Some(None) => Mark::Nothing(nothing),
        None if asking => Mark::Asking,
        None => Mark::Pending,
    }
}

/// `none` first, then each target as `name · grade` with the dots aligned.
fn target_options(session: &Session, none: &str, targets: Vec<usize>) -> Vec<(String, Option<usize>)> {
    let rows: Vec<(String, Option<String>)> =
        targets.iter().map(|&t| (session.names[t].clone(), Some(grade_text(session.goal.grades[t])))).collect();
    let mut options = vec![(none.to_string(), None)];
    options.extend(dotted(&rows).into_iter().zip(targets.into_iter().map(Some)));
    options
}

fn report(session: &Session, s: &State) -> io::Result<()> {
    redraw(&display::session_view(session), &None)?;
    print_lines(board_box(session, s, "현재 잠금"));
    print_lines(summary(session, s));
    println!();
    if let Some([why, advice, change]) = display::release_notice(session, s) {
        println!("{}", paint(&why, Style::bold(PEACH)));
        println!("{}", paint(&advice, Style::bold(PEACH)));
        println!("{}", paint(&change, Style::plain(TEXT)));
        println!();
    }
    print_lines(single_hit_table(session, s));
    let multi = session.multi_hit_mass(s);
    if multi > 0.0 {
        let text = format!(
            "두 개 이상이 한 번에 뜰 확률은 {}예요. 그때는 '결과 입력'에서 무엇을 잠글지 볼 수 있어요.",
            format::percent(multi)
        );
        println!("{}", paint(&text, NOTE));
    }
    println!();
    Ok(())
}

enum Step {
    Back,
    /// Nothing new showed: the board stays as it is.
    NoHit,
    Complete,
    Lock(State),
}

/// What showed on each free line, then the lock set to keep.
fn ask_outcome(session: &Session, s: &State) -> io::Result<Step> {
    let free: Vec<usize> = session.lines().into_iter().filter(|l| s.on_line(*l).is_none()).collect();
    let view = display::session_view(session);
    let mut picks: Vec<Option<usize>> = Vec::new();
    let mut memory: Vec<Option<Option<usize>>> = vec![None; free.len()]; // last answer per line, kept across h
    loop {
        let shown = s.union(&State::new(free.iter().zip(&picks).filter_map(|(&l, t)| t.map(|t| (l, t)))));
        // locked lines show their lock; free lines their answer so far, the asked one marked
        let marks: Vec<(usize, Mark)> = session
            .lines()
            .into_iter()
            .map(|line| match s.on_line(line) {
                Some(t) => (line, Mark::Target(t)),
                None => {
                    let i = free.iter().position(|l| *l == line).expect("a free line");
                    (line, answer_mark(picks.get(i).copied(), i == picks.len(), NOT_SHOWN))
                }
            })
            .collect();
        if picks.len() < free.len() {
            redraw(&view, &None)?;
            print_lines(progress_box(session, &marks, "이번 결과"));
            let line = free[picks.len()];
            let fitting = session.fitting(line, |t| !s.has_target(t) && !picks.contains(&Some(t)));
            let options = target_options(session, "목표 옵션이 아님 (또는 등급이 다름)", fitting);
            let default = memory[picks.len()].and_then(|m| options.iter().position(|(_, t)| *t == m)).unwrap_or(0);
            match prompt::select(&format!("{line}번 줄에 뜬 옵션은?"), &options, default, true, true)? {
                Answer::Value(t) => {
                    memory[picks.len()] = Some(t);
                    picks.push(t);
                }
                Answer::Back if picks.is_empty() => return Ok(Step::Back),
                Answer::Back => {
                    picks.pop();
                }
            }
            continue;
        }
        if shown.is_empty() {
            return Ok(Step::NoHit); // nothing locked, nothing shown: nothing to choose
        }
        if session.problem.terminal(&shown) {
            return Ok(Step::Complete);
        }
        let choices = session.choices(s, &shown);
        let blocks: Vec<(Vec<String>, State)> =
            choice_blocks(session, &choices).into_iter().zip(choices.iter().map(|c| c.lock.clone())).collect();
        let default = choices.iter().position(|c| c.best).unwrap_or(0);
        redraw(&view, &None)?;
        print_lines(progress_box(session, &marks, "이번 결과"));
        match prompt::select_blocks("무엇을 잠글까요?", &blocks, default)? {
            Answer::Value(lock) => return Ok(Step::Lock(lock)),
            Answer::Back => {
                picks.pop();
            }
        }
    }
}

#[derive(Clone)]
enum Next {
    /// Drop the locks the policy drops even when nothing new shows.
    Release(State),
    Step,
    State,
    Setup,
    Quit,
}

fn session_loop() -> io::Result<()> {
    let chart = guide::option_chart();
    let mut session = setup(&chart, None, false)?;
    let mut message: Option<String> = None;
    loop {
        // the lock state, asked fresh after setup or a completed board
        let Some(mut s) = ask_state(&session, None, message.take())? else {
            session = setup(&chart, Some(&session.goal), true)?;
            continue;
        };
        loop {
            report(&session, &s)?;
            let release = format::worth_releasing(&session, &s);
            let mut menu = Vec::new();
            if let Some(best) = &release {
                menu.push(("추천대로 잠금 풀기".to_string(), Next::Release(best.clone())));
            }
            menu.extend([
                ("결과 입력".to_string(), Next::Step),
                ("현재 잠금 다시 입력".to_string(), Next::State),
                ("목표 다시 설정".to_string(), Next::Setup),
                ("종료".to_string(), Next::Quit),
            ]);
            let Answer::Value(next) = prompt::select("다음", &menu, 0, true, false)? else {
                continue; // h is disabled here
            };
            match next {
                Next::Quit => return Ok(()),
                Next::Release(best) => s = best,
                Next::Step => match ask_outcome(&session, &s)? {
                    Step::Back | Step::NoHit => {}
                    Step::Lock(lock) => s = lock,
                    Step::Complete => {
                        message = Some("완성! 축하해요. 새 어빌리티의 잠금을 입력해요.".into());
                        break;
                    }
                },
                Next::State => {
                    if let Some(new) = ask_state(&session, Some(&s), None)? {
                        s = new;
                    }
                }
                Next::Setup => {
                    session = setup(&chart, Some(&session.goal), false)?;
                    break;
                }
            }
        }
    }
}

pub fn run() -> io::Result<()> {
    match session_loop() {
        Err(err) if prompt::is_interrupt(&err) => {
            println!("{}", paint("종료", NOTE));
            Ok(())
        }
        result => result,
    }
}
