//! Interactive front end (docs/tui.md): the goal once, then any lock state -> what is left to
//! pay and what to lock when a target shows.
//!
//! Every step clears the screen and redraws it with the goal box on top, so answered
//! questions do not pile up. j/k move, l or Enter answers, h goes back.

use std::io;

use crate::chart::Chart;
use crate::display::{self, SetupView, board_box, choice_blocks, minimum_text, setup_box, single_hit_table, summary};
use crate::guide::{self, Goal, Session};
use crate::prompt::{self, Answer};
use crate::strategy::State;
use crate::theme::{NOTE, PEACH, Style, paint};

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

/// The last setup question; `setup` starts there when the player backs out of the board.
const EVENT_STEP: usize = usize::MAX;

/// Targets, a minimum grade per target, then the event. Earlier answers are the defaults.
/// Starts at the event question when `at_end`.
fn setup(chart: &Chart, prev: Option<&Goal>, at_end: bool) -> io::Result<Session> {
    let count = chart.line_grade.len();
    let choices = guide::target_choices(chart);
    let items: Vec<(String, usize)> = choices.iter().map(|&o| (chart.names[o].clone(), o)).collect();
    let mut targets: Vec<usize> = prev.map(|g| g.targets.clone()).unwrap_or_default();
    let mut minimums: Vec<Option<&'static str>> =
        prev.map(|g| g.minimums.iter().map(|m| Some(*m)).collect()).unwrap_or_default();
    let mut event = prev.map(|g| g.event);
    let mut step = if at_end && prev.is_some() { EVENT_STEP } else { 0 };
    let mut forward = true; // which way a skipped grade question moves
    let mut message: Option<String> = None;
    loop {
        let grade_step = (1..=count).contains(&step);
        let answered = if step == EVENT_STEP { count } else { step.saturating_sub(1) };
        let view = SetupView {
            targets: if step == 0 {
                Vec::new()
            } else {
                targets
                    .iter()
                    .enumerate()
                    .map(|(i, &o)| (chart.names[o].clone(), minimums[i].filter(|_| i < answered)))
                    .collect()
            },
            reset_type: (step == EVENT_STEP).then(|| goal_reset(&minimums)),
            event: None,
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
            if new != targets {
                minimums = vec![None; count];
                targets = new;
            }
            minimums.resize(count, None);
            step = 1;
            forward = true;
        } else if grade_step {
            let i = step - 1;
            let grades = guide::grade_choices(chart, targets[i]);
            if let [only] = grades[..] {
                minimums[i] = Some(only);
                step = if forward { next_step(step, count) } else { step - 1 };
                continue;
            }
            redraw(&view, &message)?;
            let options: Vec<(String, &'static str)> = grades.iter().map(|g| (minimum_text(g), *g)).collect();
            let default = minimums[i].and_then(|m| grades.iter().position(|g| *g == m)).unwrap_or(0);
            let question = format!("{}: 최소 등급은?", chart.names[targets[i]]);
            match prompt::select(&question, &options, default, true, true)? {
                Answer::Value(grade) => {
                    minimums[i] = Some(grade);
                    step = next_step(step, count);
                    forward = true;
                }
                Answer::Back => {
                    step -= 1;
                    forward = false;
                }
            }
        } else {
            redraw(&view, &message)?;
            let options = vec![("예 · 반값 가격".to_string(), true), ("아니요 · 정가".to_string(), false)];
            let default = usize::from(event == Some(false));
            match prompt::select("반값 이벤트 기간인가요?", &options, default, true, true)? {
                Answer::Back => {
                    step = count;
                    forward = false;
                }
                Answer::Value(on) => {
                    event = Some(on);
                    let goal = Goal {
                        targets: targets.clone(),
                        minimums: minimums.iter().flatten().copied().collect(),
                        event: on,
                    };
                    match Session::new(goal) {
                        Some(session) => return Ok(session),
                        None => {
                            message = Some("이 목표로는 옵션을 모두 배치할 수 없어요. 옵션을 다시 골라 주세요.".into());
                            step = 0;
                        }
                    }
                }
            }
        }
    }
}

fn next_step(step: usize, count: usize) -> usize {
    if step >= count { EVENT_STEP } else { step + 1 }
}

fn goal_reset(minimums: &[Option<&'static str>]) -> &'static str {
    let goal = Goal { targets: Vec::new(), minimums: minimums.iter().flatten().copied().collect(), event: false };
    goal.reset_type()
}

// --- The board ---------------------------------------------------------------------------

/// The current locks, one line at a time; `None` on h from the first line. `current`
/// preselects each line's answer.
fn ask_state(session: &Session, current: Option<&State>, mut message: Option<String>) -> io::Result<Option<State>> {
    let lines = session.lines();
    let view = display::session_view(session);
    let mut picks: Vec<Option<usize>> = Vec::new();
    loop {
        if picks.len() == lines.len() {
            let s = State::new(lines.iter().zip(&picks).filter_map(|(&l, t)| t.map(|t| (l, t))));
            if !session.problem.terminal(&s) {
                return Ok(Some(s));
            }
            message = Some("이미 완성된 상태예요.".into());
            picks.pop();
        }
        let partial = State::new(lines.iter().zip(&picks).filter_map(|(&l, t)| t.map(|t| (l, t))));
        redraw(&view, &message)?;
        message = None;
        print_lines(board_box(session, &partial, "현재 잠금"));

        let line = lines[picks.len()];
        let mut options = vec![("잠그지 않음".to_string(), None)];
        for t in session.fitting(line, |t| !picks.contains(&Some(t))) {
            options.push((target_label(session, t), Some(t)));
        }
        let earlier = current.and_then(|s| s.on_line(line));
        let default = options.iter().position(|(_, t)| *t == earlier).unwrap_or(0);
        match prompt::select(&format!("{line}번 줄에 잠근 옵션은?"), &options, default, true, true)? {
            Answer::Value(t) => picks.push(t),
            Answer::Back if picks.is_empty() => return Ok(None),
            Answer::Back => {
                picks.pop();
            }
        }
    }
}

fn target_label(session: &Session, t: usize) -> String {
    format!("{} · {}", session.names[t], minimum_text(session.goal.minimums[t]))
}

fn report(session: &Session, s: &State) -> io::Result<()> {
    redraw(&display::session_view(session), &None)?;
    print_lines(board_box(session, s, "현재 잠금"));
    print_lines(summary(session, s));
    println!();
    print_lines(single_hit_table(session, s));
    let multi = session.multi_hit_mass(s);
    if multi > 0.0 {
        let text = format!(
            "두 개 이상이 한 번에 뜰 확률은 {}예요. 그때는 '결과 입력'에서 무엇을 잠글지 볼 수 있어요.",
            display::percent(multi)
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
    loop {
        let shown = s.union(&State::new(free.iter().zip(&picks).filter_map(|(&l, t)| t.map(|t| (l, t)))));
        if picks.len() < free.len() {
            redraw(&view, &None)?;
            print_lines(board_box(session, &shown, "이번 결과"));
            let line = free[picks.len()];
            let mut options = vec![("목표 옵션이 아님 (또는 등급 미달)".to_string(), None)];
            for t in session.fitting(line, |t| !s.has_target(t) && !picks.contains(&Some(t))) {
                options.push((target_label(session, t), Some(t)));
            }
            match prompt::select(&format!("{line}번 줄에 뜬 옵션은?"), &options, 0, true, true)? {
                Answer::Value(t) => picks.push(t),
                Answer::Back if picks.is_empty() => return Ok(Step::Back),
                Answer::Back => {
                    picks.pop();
                }
            }
            continue;
        }
        if shown == *s {
            return Ok(Step::NoHit);
        }
        if session.problem.terminal(&shown) {
            return Ok(Step::Complete);
        }
        let choices = session.choices(s, &shown);
        let blocks: Vec<(Vec<String>, State)> =
            choice_blocks(session, &choices).into_iter().zip(choices.iter().map(|c| c.lock.clone())).collect();
        let default = choices.iter().position(|c| c.best).unwrap_or(0);
        redraw(&view, &None)?;
        print_lines(board_box(session, &shown, "이번 결과"));
        println!("{}", paint(&display::currency_note(session), NOTE));
        match prompt::select_blocks("무엇을 잠글까요?", &blocks, default)? {
            Answer::Value(lock) => return Ok(Step::Lock(lock)),
            Answer::Back => {
                picks.pop();
            }
        }
    }
}

#[derive(Clone, Copy)]
enum Next {
    Step,
    State,
    Setup,
    Quit,
}

fn session_loop() -> io::Result<()> {
    let chart = guide::option_chart();
    let mut session = setup(&chart, None, false)?;
    let mut message: Option<String> = None;
    let mut current: Option<State> = None;
    loop {
        // the lock state, asked fresh after setup or a completed board
        let Some(mut s) = ask_state(&session, current.as_ref(), message.take())? else {
            session = setup(&chart, Some(&session.goal), true)?;
            continue;
        };
        loop {
            report(&session, &s)?;
            let menu = vec![
                ("결과 입력".to_string(), Next::Step),
                ("현재 잠금 다시 입력".to_string(), Next::State),
                ("목표 다시 설정".to_string(), Next::Setup),
                ("종료".to_string(), Next::Quit),
            ];
            let Answer::Value(next) = prompt::select("다음", &menu, 0, true, false)? else {
                continue; // h is disabled here
            };
            match next {
                Next::Quit => return Ok(()),
                Next::Step => match ask_outcome(&session, &s)? {
                    Step::Back | Step::NoHit => {}
                    Step::Lock(lock) => s = lock,
                    Step::Complete => {
                        message = Some("완성! 축하해요. 새 어빌리티의 잠금을 입력해요.".into());
                        current = None;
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
                    current = None;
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
