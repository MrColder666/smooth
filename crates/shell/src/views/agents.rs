//! The AI bar: what the coding agents run, how far they have got, and what they ask.
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Shared;
use smooth_core::agents::{Agent, Ask, OptionItem, Question, Source, Timeline};
use smooth_core::i18n::tr;
use smooth_core::rect;

const W: f32 = 520.0;
const PAD: f32 = 18.0;
const HEAD: f32 = 42.0;
const FIELD_H: f32 = 40.0;
const SEP: &str = " · ";
/// Room for the timeline line in an agent card: gap + label row + gap + bar.
const PLAN_H: f32 = 34.0;

fn shorten(s: &str, limit: usize) -> String {
    let s = s.trim();
    if s.chars().count() <= limit {
        return s.into();
    }
    let mut out: String = s.chars().take(limit.saturating_sub(1)).collect();
    out.push('…');
    out
}
pub fn clip(sh: &Shared, s: &str, size: f32, weight: u16, max: f32) -> String {
    if sh.measure(s, size, weight, None).0 <= max {
        return s.into();
    }
    let mut out = String::new();
    for c in s.chars() {
        let mut probe = out.clone();
        probe.push(c);
        probe.push('…');
        if sh.measure(&probe, size, weight, None).0 > max {
            break;
        }
        out.push(c);
    }
    out.push('…');
    out
}
fn text_height(sh: &Shared, s: &str, size: f32, width: f32) -> f32 {
    if s.trim().is_empty() {
        0.0
    } else {
        sh.measure(s, size, 400, Some(width)).1.ceil().max(size + 4.0)
    }
}
fn option_height(o: &OptionItem) -> f32 {
    if o.description.trim().is_empty() {
        34.0
    } else {
        48.0
    }
}

pub fn progress_text(a: &Agent, sh: &Shared, max: f32) -> String {
    let p = &a.progress;
    let mut parts = vec![];
    if p.turn > 0 {
        parts.push(tr("Turn {}").replace("{}", &p.turn.to_string()));
    }
    if p.step > 0 {
        parts.push(tr("Step {}").replace("{}", &p.step.to_string()));
    }
    if p.steps > 0 {
        parts.push(tr("{} steps").replace("{}", &p.steps.to_string()));
    }
    clip(sh, &parts.join(" · "), 11.5, 400, max)
}
/// A short version for the closed pill.
pub fn short(a: &Agent) -> String {
    let p = &a.progress;
    let mut out = super::bar::doing(a.phase).to_string();
    if !a.phase.waits() && (p.step > 0 || p.turn > 0) {
        out.push_str(SEP);
        if p.step > 0 {
            out.push_str(&tr("Step {}").replace("{}", &p.step.to_string()));
        } else {
            out.push_str(&tr("Turn {}").replace("{}", &p.turn.to_string()));
        }
    }
    out
}
/// Whole percent of the active timeline tree, for compact labels.
pub fn timeline_percent(t: &Timeline) -> String {
    format!("{}%", t.percent())
}
/// The spoken label of the timeline state, e.g. "Timeline 62%".
pub fn timeline_label(t: &Timeline) -> String {
    tr("Timeline {}%").replace("{}", &timeline_percent(t))
}
/// A slim segmented bar, coloured like the Harness Timeline plugin: finished work is
/// green, work in progress is the accent, waiting work is the track and blocked work is
/// amber. A pending segment draws nothing, leaving the track visible under it.
pub fn timeline_bar(ui: &mut Ui, r: smooth_core::Rect, t: &Timeline) {
    let c = ui.c;
    let (done, active, pending, blocked) = (
        t.done.max(0.0),
        t.active.max(0.0),
        t.pending.max(0.0),
        t.blocked.max(0.0),
    );
    let total = done + active + pending + blocked;
    if r.w <= 0.0 || r.h <= 0.0 || !(total > 0.0) {
        return;
    }
    let radius = r.h / 2.0;
    ui.p.fill(r, radius, c.track);
    let mut x = r.x;
    let mut left = r.w;
    for (fraction, color) in [
        (done, Some(c.good)),
        (active, Some(c.accent)),
        (pending, None),
        (blocked, Some(c.warn.alpha(0.6))),
    ] {
        let w = (fraction / total * r.w).clamp(0.0, left);
        if let Some(color) = color {
            if w >= 0.5 {
                ui.p.fill(rect(x, r.y, w, r.h), radius, color);
            }
        }
        x += w;
        left -= w;
    }
}
/// The timeline line of an agent card: tree title, percent, and its segmented bar.
fn timeline_row(ui: &mut Ui, r: &mut smooth_core::Rect, t: &Timeline) {
    let (c, sh) = (ui.c, ui.p.shared());
    let mut head = r.cut_top(16.0);
    let pct = timeline_percent(t);
    let pw = sh.measure(&pct, 11.5, 600, None).0.ceil() + 2.0;
    ui.right(&pct, head.cut_right(pw), 11.5, 600, c.text);
    head.cut_right(8.0);
    let title = if t.title.trim().is_empty() { tr("Timeline").to_string() } else { t.title.clone() };
    ui.text(&clip(sh, &title, 11.5, 500, head.w), head, 11.5, 500, c.dim);
    r.cut_top(6.0);
    timeline_bar(ui, r.cut_top(6.0), t);
}
fn why_not(a: &Agent, ask: &Ask, q: &Question) -> &'static str {
    if a.source == Source::Minimax {
        tr("MiniMax Code doesn't offer an external answer API")
    } else if a.source == Source::WorkBuddy {
        tr("WorkBuddy doesn't offer an external answer API")
    } else if a.source == Source::Dsh && q.multi {
        tr("Multiple choice: answer in the app")
    } else if a.source == Source::Dsh && ask.questions.len() > 1 {
        tr("Several questions: answer in the app")
    } else {
        tr("This question is open in the app")
    }
}
fn is_target(st: &State, a: &Agent, ask: &Ask, q: &Question) -> bool {
    let agent = a.id.strip_prefix(Source::Dsh.prefix()).unwrap_or(&a.id);
    st.answer_target.as_ref().is_some_and(|(id, call, question)| id == agent && call == &ask.call && question == &q.id)
}
fn question_height(st: &State, sh: &Shared, a: &Agent, ask: &Ask, q: &Question, w: f32) -> f32 {
    let mut h = 0.0;
    if !q.header.is_empty() {
        h += 18.0;
    }
    h += text_height(sh, &shorten(&q.text, 700), 13.0, w) + 5.0;
    if !q.detail.is_empty() {
        h += text_height(sh, &shorten(&q.detail, 360), 11.5, w) + 4.0;
    }
    for o in &q.options {
        h += option_height(o) + 5.0;
    }
    if q.answerable {
        if is_target(st, a, ask, q) {
            h += FIELD_H + 8.0;
        }
    } else {
        h += 22.0;
    }
    h + 2.0
}
fn agent_height(st: &State, sh: &Shared, a: &Agent, w: f32) -> f32 {
    let inner = (w - 28.0).max(80.0);
    let mut h = 24.0 + HEAD + 36.0;
    if a.timeline.is_some() {
        h += PLAN_H;
    }
    if a.phase.waits() && a.asks.is_empty() {
        h += 22.0;
    }
    for ask in &a.asks {
        if !ask.title.is_empty() {
            h += 20.0;
        }
        for q in &ask.questions {
            h += question_height(st, sh, a, ask, q, inner);
        }
        h += 6.0;
    }
    h + 2.0
}
fn content_height(st: &State, sh: &Shared, w: f32) -> f32 {
    st.active_agents().iter().map(|a| agent_height(st, sh, a, w) + 10.0).sum()
}

pub fn size(st: &State, sh: &Shared, ctx: Ctx) -> (f32, f32) {
    let list = st.active_agents();
    let body = if list.is_empty() { 72.0 } else { content_height(st, sh, W - PAD * 2.0).min((ctx.h - 150.0).max(180.0)) };
    let h = PAD + HEAD + 8.0 + body + PAD;
    (W.min(ctx.w - 24.0), h.min(ctx.h - 24.0))
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let list = st.active_agents();
    let mut a = ui.p.area().inset(PAD, PAD);
    let mut head = a.cut_top(HEAD);
    ui.p.icon(g::CODE, head.cut_left(26.0).center(26.0, 26.0), 19.0, c.accent);
    head.cut_left(8.0);
    ui.text(tr("AI overview"), rect(head.x, head.y + 1.0, head.w, 22.0), 16.0, 600, c.text);
    let n = list.len();
    let sub = if n == 0 { String::new() } else { tr("{} tasks").replace("{}", &n.to_string()) };
    ui.text(&sub, rect(head.x, head.y + 23.0, head.w, 16.0), 11.5, 400, c.dim);
    a.cut_top(8.0);
    if list.is_empty() {
        ui.empty(a, g::CODE, tr("No AI is running"), tr("Open an AI app to get started"));
        return;
    }
    ui.out.body = Some((a, content_height(st, ui.p.shared(), a.w).max(1.0)));
}

pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let list = st.active_agents();
    let mut a = ui.p.area();
    let width = a.w;
    for agent in list {
        let h = agent_height(st, ui.p.shared(), agent, width);
        let card = a.cut_top(h);
        ui.p.fill(card, 18.0, c.card);
        let mut r = card.inset(14.0, 12.0);
        let mut head = r.cut_top(HEAD);
        let icon = head.cut_left(34.0).center(32.0, 32.0);
        match st.agent_app(agent.source) {
            Some(app) => ui.picture(&IconRef::App(app.id.clone()), icon),
            None => ui.p.icon(g::CODE, icon, 17.0, c.dim),
        }
        head.cut_left(10.0);
        let open = head.cut_right(64.0).center(64.0, 30.0);
        ui.button(open, None, tr("Open"), Kind::Normal, Act::Agent(agent.id.clone()));
        head.cut_right(8.0);
        let title = clip(ui.p.shared(), &agent.title, 13.5, 600, head.w);
        ui.text(&title, rect(head.x, head.y, head.w, 19.0), 13.5, 600, c.text);
        let sub = [agent.source.app(), agent.project.as_str()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
        ui.text(&clip(ui.p.shared(), &sub, 11.0, 400, head.w), rect(head.x, head.y + 20.0, head.w, 15.0), 11.0, 400, c.dim);
        r.cut_top(6.0);

        let mut status = r.cut_top(22.0);
        let progress = progress_text(agent, ui.p.shared(), (status.w * 0.58).max(50.0));
        if !progress.is_empty() {
            let pw = (ui.p.measure(&progress, 11.5, 400).min(status.w * 0.58) + 2.0).ceil();
            ui.right(&progress, status.cut_right(pw), 11.5, 400, c.dim);
            status.cut_right(8.0);
        }
        let wait = agent.phase.waits();
        ui.text(&clip(ui.p.shared(), super::bar::doing(agent.phase), 12.0, 500, status.w), status, 12.0, 500, if wait { c.warn } else { c.dim });
        if let Some(t) = &agent.timeline {
            r.cut_top(6.0);
            timeline_row(ui, &mut r, t);
        }
        r.cut_top(8.0);

        if agent.phase.waits() && agent.asks.is_empty() {
            let reason = tr("This question is open in the app");
            let _ = ui.para(reason, r.cut_top(18.0), 11.5, c.dim);
            r.cut_top(4.0);
        }
        for ask in &agent.asks {
            if !ask.title.is_empty() {
                let title = clip(ui.p.shared(), &ask.title, 12.0, 600, r.w);
                ui.text(&title, r.cut_top(20.0), 12.0, 600, c.dim);
            }
            for q in &ask.questions {
                question(ui, &mut r, agent, ask, q);
            }
            r.cut_top(6.0);
        }
        a.cut_top(10.0);
    }
}

fn question(ui: &mut Ui, r: &mut smooth_core::Rect, agent: &Agent, ask: &Ask, q: &Question) {
    let (st, c) = (ui.st, ui.c);
    if !q.header.is_empty() {
        let header = clip(ui.p.shared(), &q.header, 11.5, 600, r.w);
        ui.text(&header, r.cut_top(18.0), 11.5, 600, c.accent);
    }
    let text = shorten(&q.text, 700);
    let h = text_height(ui.p.shared(), &text, 13.0, r.w);
    ui.para(&text, r.cut_top(h), 13.0, c.text);
    r.cut_top(5.0);
    if !q.detail.is_empty() {
        let detail = shorten(&q.detail, 360);
        let h = text_height(ui.p.shared(), &detail, 11.5, r.w);
        ui.para(&detail, r.cut_top(h), 11.5, c.dim);
        r.cut_top(4.0);
    }
    for o in &q.options {
        let h = option_height(o);
        let row = r.cut_top(h);
        ui.p.fill(row, 10.0, if q.answerable { c.track } else { c.track.alpha(0.58) });
        let line = row.inset(12.0, 0.0);
        if o.description.trim().is_empty() {
            ui.text(&clip(ui.p.shared(), &o.label, 12.5, 500, line.w), line, 12.5, 500, if q.answerable { c.text } else { c.dim });
        } else {
            ui.text(&clip(ui.p.shared(), &o.label, 12.5, 500, line.w), rect(line.x, line.y + 5.0, line.w, 18.0), 12.5, 500, if q.answerable { c.text } else { c.dim });
            ui.text(&clip(ui.p.shared(), &o.description, 11.0, 400, line.w), rect(line.x, line.y + 23.0, line.w, 16.0), 11.0, 400, c.dim);
        }
        if q.answerable {
            let label = format!("{}: {}", tr("Answer"), o.label);
            ui.spot(row, &label, 10.0, Act::Answer(AnswerAct {
                agent: agent.id.strip_prefix(Source::Dsh.prefix()).unwrap_or(&agent.id).to_string(),
                call: ask.call.clone(),
                question: q.id.clone(),
                selected: vec![o.label.clone()],
                custom: String::new(),
            }));
        }
        r.cut_top(5.0);
    }
    if q.answerable {
        if is_target(st, agent, ask, q) {
            let mut row = r.cut_top(FIELD_H);
            let send = row.cut_right(72.0);
            row.cut_right(8.0);
            ui.field(row, Field::Answer, tr("Type your answer…"), Some(g::RIGHT), 13.0);
            ui.button(send, None, tr("Send"), Kind::Normal, Act::Submit(Field::Answer));
            r.cut_top(8.0);
        }
    } else {
        let note = why_not(agent, ask, q);
        let line = clip(ui.p.shared(), note, 11.5, 400, r.w);
        ui.text(&line, r.cut_top(18.0), 11.5, 400, c.faint);
        r.cut_top(4.0);
    }
    r.cut_top(2.0);
}
