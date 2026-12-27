//! What the agents of T3 Code, DeepSeek Harness, MiniMax Code and WorkBuddy are doing,
//! worked out from their own records.
use crate::config::Agents;
use serde_json::Value;
use std::collections::HashMap;

/// One choice of a question an agent asks.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OptionItem {
    pub label: String,
    pub description: String,
}

/// One question inside an ask. Not all apps let another program answer it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Question {
    pub id: String,
    pub header: String,
    pub text: String,
    pub detail: String,
    pub options: Vec<OptionItem>,
    pub multi: bool,
    /// Smooth can submit this question through the app's own local API.
    pub answerable: bool,
}

/// One questionnaire waiting for the user. A DeepSeek Harness call normally
/// carries one ask for all of its questions; MiniMax Code keeps them together.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ask {
    pub call: String,
    pub title: String,
    pub questions: Vec<Question>,
}

/// How far the current piece of work has got. What an app does not report stays zero.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Progress {
    pub turns: u32,
    pub turn: u32,
    pub steps: u32,
    pub step: u32,
    pub pending: u32,
}

/// One task of a DeepSeek Harness Timeline tree, as the session projection stores it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TimelineTask {
    pub id: String,
    pub parent: Option<String>,
    pub status: String,
    /// Completed and total units of a leaf task.
    pub done: [f64; 2],
    /// The task's weight among its siblings.
    pub time_share: f64,
}

/// A measured Timeline task tree. The Harness plugin weighs tasks under the same parent
/// by `timeShare` and splits the remaining work into done / active / pending / blocked.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Timeline {
    pub title: String,
    /// Overall completion in 0..=1. A tree that is not done stays below 1.
    pub progress: f32,
    /// Weighted shares of the work; the four parts add up to 1.
    pub done: f32,
    pub active: f32,
    pub pending: f32,
    pub blocked: f32,
    /// Derived status of the tree: done, active, blocked, paused or pending.
    pub status: String,
}

impl Timeline {
    /// Whole percent for a compact label. Incomplete work never shows 100%.
    pub fn percent(&self) -> u32 {
        let p = self.progress.clamp(0.0, 1.0);
        if p >= 1.0 {
            100
        } else {
            ((p * 100.0).floor() as u32).min(99)
        }
    }
}

/// Weighted progress by state. The order matches the Timeline plugin's segmented bar:
/// done, active, pending, blocked.
#[derive(Clone, Debug)]
struct PlanMeasure {
    progress: f64,
    status: String,
    parts: [f64; 4],
}

fn remainder(state: &str) -> usize {
    match state {
        "active" => 1,
        "blocked" => 3,
        _ => 2,
    }
}

fn leaf_measure(task: &TimelineTask) -> PlanMeasure {
    let progress = if task.status == "done" {
        1.0
    } else if task.done[1] > 0.0 && task.done[1].is_finite() {
        (task.done[0] / task.done[1]).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let mut parts = [0.0; 4];
    parts[0] = progress;
    parts[remainder(&task.status)] = 1.0 - progress;
    PlanMeasure { progress, status: task.status.clone(), parts }
}

fn visit(key: Option<&str>, live: &[&TimelineTask], children: &HashMap<Option<&str>, Vec<usize>>) -> Option<PlanMeasure> {
    let rows = children.get(&key)?;
    let mut values: Vec<(f64, PlanMeasure)> = Vec::with_capacity(rows.len());
    for &i in rows {
        let task = live[i];
        let measure = visit(Some(task.id.as_str()), live, children).unwrap_or_else(|| leaf_measure(task));
        let share = if task.time_share > 0.0 && task.time_share.is_finite() { task.time_share } else { 1.0 };
        values.push((share, measure));
    }
    if values.is_empty() {
        return None;
    }
    let largest = values.iter().map(|(s, _)| *s).fold(0.0_f64, f64::max).max(f64::MIN_POSITIVE);
    let total: f64 = values.iter().map(|(s, _)| s / largest).sum();
    if !(total > 0.0) {
        return None;
    }
    let states: Vec<&str> = values.iter().map(|(_, m)| m.status.as_str()).collect();
    let status = if states.iter().all(|s| *s == "done") {
        "done"
    } else if states.contains(&"active") {
        "active"
    } else if states.contains(&"blocked") {
        "blocked"
    } else if states.contains(&"paused") {
        "paused"
    } else {
        "pending"
    };
    let progress = if status == "done" {
        1.0
    } else {
        (values.iter().map(|(s, m)| (s / largest) * m.progress).sum::<f64>() / total).clamp(0.0, 0.9999)
    };
    let mut parts = [0.0; 4];
    for (share, m) in &values {
        let weight = (share / largest) / total;
        for (k, part) in parts.iter_mut().enumerate() {
            *part += weight * m.parts[k];
        }
    }
    parts[0] = progress;
    let rest = parts[1] + parts[2] + parts[3];
    for part in parts.iter_mut().skip(1) {
        *part = if rest == 0.0 { 0.0 } else { (*part / rest) * (1.0 - progress) };
    }
    if rest == 0.0 {
        parts[remainder(status)] = 1.0 - progress;
    }
    Some(PlanMeasure { progress, status: status.into(), parts })
}

/// The same calculation as the Harness Timeline plugin's `measureAll(tasks, true)` at the
/// virtual root: children are weighed by `timeShare`, retired tasks are ignored, and an
/// unfinished tree never reaches 100%.
pub fn measure_timeline(tasks: &[TimelineTask]) -> Option<Timeline> {
    let live: Vec<&TimelineTask> = tasks.iter().filter(|t| t.status != "retired").collect();
    if live.is_empty() {
        return None;
    }
    let mut children: HashMap<Option<&str>, Vec<usize>> = HashMap::new();
    for (i, task) in live.iter().enumerate() {
        children.entry(task.parent.as_deref()).or_default().push(i);
    }
    let root = visit(None, &live, &children)?;
    Some(Timeline {
        title: String::new(),
        progress: root.progress as f32,
        done: root.parts[0] as f32,
        active: root.parts[1] as f32,
        pending: root.parts[2] as f32,
        blocked: root.parts[3] as f32,
        status: root.status,
    })
}

/// Which program a thread belongs to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Source {
    #[default]
    T3,
    Dsh,
    Minimax,
    WorkBuddy,
}
impl Source {
    /// The name of the program, as Windows lists it.
    pub fn app(self) -> &'static str {
        match self {
            Source::T3 => "T3 Code",
            Source::Dsh => "DeepSeek Harness",
            Source::Minimax => "MiniMax Code",
            Source::WorkBuddy => "WorkBuddy",
        }
    }
    /// The prefix that keeps ids of different programs apart.
    pub fn prefix(self) -> &'static str {
        match self {
            Source::T3 => "t3:",
            Source::Dsh => "dsh:",
            Source::Minimax => "minimax:",
            Source::WorkBuddy => "workbuddy:",
        }
    }
}

/// One thread the way T3 Code keeps it. What does not apply is empty.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Row {
    pub id: String,
    pub title: String,
    pub project: String,
    /// The thread that started this one to do a part of its work.
    pub parent: String,
    /// The last run that has begun, and how it is going.
    pub run: String,
    pub status: String,
    /// Another message is waiting for its turn.
    pub queued: bool,
    /// What kind of answer it asks for.
    pub request: String,
    /// Work that goes on after the run, as JSON.
    pub background: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// Stopped by the user, or never started.
    Idle,
    Working,
    /// It has asked something.
    Question,
    /// It wants to do something it may not do by itself.
    Approval,
    Done,
    Failed,
}
impl Phase {
    /// Nothing happens until the user does something.
    pub fn waits(self) -> bool {
        matches!(self, Phase::Question | Phase::Approval)
    }
    pub fn wanted(self, by: Agents) -> bool {
        match by {
            Agents::Off => false,
            Agents::Needed => self.waits() || self == Phase::Failed,
            Agents::All => self.waits() || matches!(self, Phase::Failed | Phase::Done),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Agent {
    pub id: String,
    pub title: String,
    pub project: String,
    pub run: String,
    pub phase: Phase,
    pub source: Source,
    pub asks: Vec<Ask>,
    pub progress: Progress,
    /// The active task tree of the DeepSeek Harness Timeline plugin, when there is one.
    pub timeline: Option<Timeline>,
}
impl Agent {
    pub fn new(source: Source, id: &str, title: &str, project: &str, run: &str, phase: Phase) -> Agent {
        Agent {
            id: format!("{}{id}", source.prefix()),
            title: title.trim().into(),
            project: project.into(),
            run: run.into(),
            phase,
            source,
            asks: vec![],
            progress: Progress::default(),
            timeline: None,
        }
    }
    pub fn waiting(&self) -> usize {
        self.asks.iter().map(|a| a.questions.len()).sum()
    }
}

/// The same rules T3 Code itself goes by.
fn phase(r: &Row) -> Phase {
    match r.request.as_str() {
        "user_input" => return Phase::Question,
        "" | "auth_refresh" => {}
        _ => return Phase::Approval,
    }
    let tasks = serde_json::from_str::<Value>(&r.background).ok();
    let tasks = tasks.as_ref().and_then(Value::as_array).map_or(&[][..], |a| a);
    let is = |t: &Value, k: &str| t[k].as_bool() == Some(true);
    if tasks.iter().any(|t| is(t, "needsUserAction")) {
        return Phase::Question;
    }
    // A command left running does not keep a thread from being done, a helper does.
    let more = r.queued || tasks.iter().any(|t| is(t, "awaited") || matches!(t["kind"].as_str(), Some("subagent" | "background_task")));
    match r.status.as_str() {
        "preparing" | "starting" | "running" | "waiting" => Phase::Working,
        "completed" if more => Phase::Working,
        "completed" => Phase::Done,
        "failed" => Phase::Failed,
        _ => Phase::Idle,
    }
}

/// The threads the user has started. When a helper of one of them waits, the thread does.
pub fn agents(rows: &[Row]) -> Vec<Agent> {
    let mut out: Vec<Agent> = rows
        .iter()
        .filter(|r| r.parent.is_empty())
        .map(|r| Agent::new(Source::T3, &r.id, &r.title, &r.project, &r.run, phase(r)))
        .collect();
    for r in rows.iter().filter(|r| !r.parent.is_empty()) {
        let asks = phase(r);
        if !asks.waits() {
            continue;
        }
        let mut top = r;
        // Helpers can have helpers. Not more often than there are rows, whatever is written there.
        for _ in 0..rows.len() {
            match rows.iter().find(|p| p.id == top.parent) {
                Some(p) => top = p,
                None => break,
            }
        }
        if let Some(a) = out
            .iter_mut()
            .find(|a| a.id.strip_prefix(Source::T3.prefix()) == Some(top.id.as_str()) && a.phase == Phase::Working)
        {
            a.phase = asks;
        }
    }
    out
}

/// What the user may want to hear about since the last look. A thread seen for the first time is no news:
/// it has only been renamed or opened again.
pub fn news<'a>(was: &[Agent], now: &'a [Agent]) -> Vec<&'a Agent> {
    now.iter()
        .filter(|a| {
            let before = was.iter().find(|b| b.id == a.id);
            match a.phase {
                Phase::Idle | Phase::Working => false,
                Phase::Question | Phase::Approval => before.is_none_or(|b| b.phase != a.phase),
                Phase::Done | Phase::Failed => before.is_some_and(|b| b.run != a.run || b.phase == Phase::Working || b.phase.waits()),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn row(id: &str, status: &str) -> Row {
        Row { id: id.into(), title: format!("{id} "), run: "1".into(), status: status.into(), ..Default::default() }
    }
    fn one(r: Row) -> Phase {
        agents(&[r])[0].phase
    }
    #[test]
    fn each_state_has_its_meaning() {
        for (s, p) in [("running", Phase::Working), ("waiting", Phase::Working), ("completed", Phase::Done), ("failed", Phase::Failed), ("interrupted", Phase::Idle), ("", Phase::Idle)] {
            assert_eq!(one(row("a", s)), p, "{s}");
        }
        assert_eq!(one(Row { request: "user_input".into(), ..row("a", "running") }), Phase::Question);
        assert_eq!(one(Row { request: "command".into(), ..row("a", "running") }), Phase::Approval);
        assert_eq!(one(Row { request: "auth_refresh".into(), ..row("a", "running") }), Phase::Working);
    }
    #[test]
    fn it_is_not_done_while_something_goes_on() {
        let with = |b: &str| one(Row { background: b.into(), ..row("a", "completed") });
        assert_eq!(one(Row { queued: true, ..row("a", "completed") }), Phase::Working);
        assert_eq!(with(r#"[{"taskId":"x","kind":"subagent"}]"#), Phase::Working);
        assert_eq!(with(r#"[{"taskId":"x","kind":"command","awaited":true}]"#), Phase::Working);
        assert_eq!(with(r#"[{"taskId":"x","kind":"command","needsUserAction":true}]"#), Phase::Question);
        for quiet in [r#"[{"taskId":"x","kind":"command"}]"#, "[]", "null", "", "{", r#"{"kind":"subagent"}"#] {
            assert_eq!(with(quiet), Phase::Done, "{quiet}");
        }
    }
    #[test]
    fn a_helper_speaks_through_its_thread() {
        let asks = Row { parent: "b".into(), request: "command".into(), ..row("c", "running") };
        let v = agents(&[row("a", "running"), Row { parent: "a".into(), ..row("b", "running") }, asks.clone()]);
        assert_eq!((v.len(), v[0].phase, v[0].title.as_str()), (1, Phase::Approval, "a"));
        // One that goes in circles.
        assert!(agents(&[Row { parent: "c".into(), ..row("b", "running") }, asks]).is_empty());
    }
    #[test]
    fn only_changes_are_news() {
        let v = |s: &str, run: &str| agents(&[Row { run: run.into(), ..row("a", s) }]);
        let phases = |was: &[Agent], now: &[Agent]| news(was, now).iter().map(|a| a.phase).collect::<Vec<_>>();
        assert_eq!(phases(&v("running", "1"), &v("completed", "1")), [Phase::Done]);
        assert_eq!(phases(&v("completed", "1"), &v("completed", "2")), [Phase::Done], "it was over before the next look");
        assert_eq!(phases(&v("completed", "1"), &v("completed", "1")), []);
        assert_eq!(phases(&[], &v("completed", "1")), []);
        assert_eq!(phases(&v("running", "1"), &v("interrupted", "1")), []);
        let asks = agents(&[Row { request: "user_input".into(), ..row("a", "running") }]);
        assert_eq!(phases(&v("running", "1"), &asks), [Phase::Question]);
        assert_eq!(phases(&asks, &asks), []);
        assert!(!Phase::Done.wanted(Agents::Needed) && Phase::Done.wanted(Agents::All) && !Phase::Question.wanted(Agents::Off));
    }
    fn plan(id: &str, parent: Option<&str>, status: &str, done: [f64; 2], share: f64) -> TimelineTask {
        TimelineTask { id: id.into(), parent: parent.map(str::to_string), status: status.into(), done, time_share: share }
    }
    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-5
    }
    #[test]
    fn timeline_weights_top_level_tasks_and_segments() {
        let tasks = [plan("a", None, "done", [1.0, 1.0], 3.0), plan("b", None, "pending", [0.0, 1.0], 1.0)];
        let t = measure_timeline(&tasks).unwrap();
        assert_eq!(t.status, "pending");
        assert!(close(t.progress, 0.75), "{}", t.progress);
        assert!(close(t.done, 0.75) && close(t.pending, 0.25) && close(t.active, 0.0) && close(t.blocked, 0.0));
        assert_eq!(t.percent(), 75);
    }
    #[test]
    fn timeline_nests_weights_and_ignores_retired() {
        let tasks = [
            plan("group", None, "pending", [0.0, 1.0], 1.0),
            plan("a", Some("group"), "done", [1.0, 1.0], 1.0),
            plan("b", Some("group"), "active", [1.0, 2.0], 3.0),
            plan("old", None, "retired", [1.0, 1.0], 100.0),
            plan("c", None, "pending", [0.0, 1.0], 1.0),
        ];
        let t = measure_timeline(&tasks).unwrap();
        // group = (1*1 + 3*0.5) / 4 = 0.625; root = (1*0.625 + 1*0) / 2 = 0.3125
        assert_eq!(t.status, "active");
        assert!(close(t.progress, 0.3125), "{}", t.progress);
        assert!(close(t.done, 0.3125), "{}", t.done);
        assert!(close(t.active, 0.1875), "{}", t.active);
        assert!(close(t.pending, 0.5), "{}", t.pending);
        assert!(close(t.blocked, 0.0));
        assert_eq!(t.percent(), 31);
    }
    #[test]
    fn timeline_never_shows_complete_while_work_remains() {
        let tasks = [plan("a", None, "done", [1.0, 1.0], 9999.0), plan("b", None, "blocked", [0.0, 1.0], 1.0)];
        let t = measure_timeline(&tasks).unwrap();
        assert_eq!(t.status, "blocked");
        assert!(t.progress < 1.0 && t.progress > 0.99, "{}", t.progress);
        assert_eq!(t.percent(), 99);
        assert!(close(t.done + t.active + t.pending + t.blocked, 1.0));
        let done = measure_timeline(&[plan("a", None, "done", [1.0, 1.0], 1.0), plan("b", None, "done", [2.0, 2.0], 1.0)]).unwrap();
        assert_eq!(done.status, "done");
        assert_eq!(done.percent(), 100);
        assert!(close(done.done, 1.0));
    }
    #[test]
    fn timeline_without_visible_tasks_is_absent() {
        assert!(measure_timeline(&[]).is_none());
        assert!(measure_timeline(&[plan("old", None, "retired", [1.0, 1.0], 1.0)]).is_none());
    }
}
