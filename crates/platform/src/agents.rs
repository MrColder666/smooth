//! The threads of T3 Code, DeepSeek Harness, MiniMax Code and WorkBuddy, from what they keep on this
//! computer. Nothing is written there.
use crate::sqlite::Db;
use smooth_core::agents::{
    measure_timeline, Agent, Ask, OptionItem, Phase, Progress, Question, Row, Source, Timeline, TimelineTask,
};
use smooth_core::usage::{Plan, Window};
use std::collections::{HashMap, HashSet};
use std::ffi::CStr;
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

fn dsh_question(q: &serde_json::Value, answerable: bool) -> Question {
    let options = q["options"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|o| {
                    let label = o["label"].as_str()?.trim().to_string();
                    (!label.is_empty()).then(|| OptionItem { label, description: o["description"].as_str().unwrap_or("").trim().to_string() })
                })
                .collect()
        })
        .unwrap_or_default();
    Question {
        id: q["id"].as_str().unwrap_or("").into(),
        header: q["header"].as_str().unwrap_or("").trim().into(),
        text: q["question"].as_str().unwrap_or("").trim().into(),
        detail: q["detail"].as_str().unwrap_or("").trim().into(),
        multi: q["multiSelect"].as_bool().unwrap_or(false),
        options,
        answerable,
    }
}

/// The timed questions of a Harness session. Only a `continued` question can be
/// answered through the Harness' local RPC; one waiting in its own window stays
/// a matter for that window.
fn dsh_asks(rows: &serde_json::Value) -> Vec<Ask> {
    let mut out = vec![];
    for item in rows["userQuestions"]["val"]["questions"]["active"].as_array().into_iter().flatten() {
        let questions: Vec<&serde_json::Value> = item["questions"].as_array().into_iter().flatten().collect();
        if questions.is_empty() {
            continue;
        }
        let state = item["state"].as_str().unwrap_or("open");
        let timed = state == "continued";
        let direct = timed && questions.len() == 1 && questions[0]["multiSelect"].as_bool() != Some(true);
        let call = item["callId"].as_str().unwrap_or("").to_string();
        if call.is_empty() {
            continue;
        }
        out.push(Ask {
            call,
            title: questions[0]["header"].as_str().unwrap_or("").trim().to_string(),
            questions: questions.into_iter().map(|q| dsh_question(q, direct)).collect(),
        });
    }
    out
}

fn dsh_progress(rows: &serde_json::Value, turn_open: bool) -> Progress {
    let stats = &rows["sessionStats"]["val"];
    let open_step = &stats["openStep"];
    let open_turn = rows["turnBoundary"]["val"]["lastTurn"].as_i64().unwrap_or(0) as u32;
    Progress {
        turns: stats["turns"].as_u64().unwrap_or(0) as u32,
        turn: open_step["turn"].as_u64().unwrap_or(open_turn as u64) as u32,
        steps: stats["steps"].as_u64().unwrap_or(0) as u32,
        step: if turn_open || rows["turnBoundary"]["val"]["openTurnStartSeq"].is_number() { open_step["step"].as_u64().unwrap_or(0) as u32 } else { 0 },
        pending: stats["pendingCalls"].as_object().map_or(0, |o| o.len() as u32),
    }
}

/// The active task tree of the Harness Timeline plugin, measured exactly as its own
/// progress bar does. Nothing is written: this reads the projected session state that
/// the Harness itself maintains.
fn dsh_timeline(rows: &serde_json::Value) -> Option<Timeline> {
    let view = &rows["timeline"]["val"]["view"];
    let active = view["activeTreeId"].as_str()?;
    let tree = view["trees"].as_array()?.iter().find(|t| t["id"].as_str() == Some(active))?;
    let tasks: Vec<TimelineTask> = tree["tasks"]
        .as_array()?
        .iter()
        .filter_map(|t| {
            let id = t["id"].as_str()?.to_string();
            let parent = t["parent"].as_str().filter(|s| !s.is_empty()).map(str::to_string);
            let done = t["done"]
                .as_array()
                .filter(|a| a.len() >= 2)
                .map(|a| [a[0].as_f64().unwrap_or(0.0), a[1].as_f64().unwrap_or(1.0)])
                .unwrap_or([0.0, 1.0]);
            Some(TimelineTask {
                id,
                parent,
                status: t["status"].as_str().unwrap_or("pending").to_string(),
                done,
                time_share: t["timeShare"].as_f64().unwrap_or(1.0),
            })
        })
        .collect();
    let mut timeline = measure_timeline(&tasks)?;
    timeline.title = tree["title"].as_str().unwrap_or("").trim().to_string();
    Some(timeline)
}

fn mm_ask(request_id: &str, raw: &str) -> Option<Ask> {
    let v = serde_json::from_str::<serde_json::Value>(raw).ok()?;
    let mut questions = vec![];
    for step in v["steps"].as_array()? {
        let options = step["options"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|o| {
                        let label = o["label"].as_str()?.trim().to_string();
                        (!label.is_empty()).then(|| OptionItem { label, description: o["description"].as_str().unwrap_or("").trim().to_string() })
                    })
                    .collect()
            })
            .unwrap_or_default();
        let text = step["question"].as_str().unwrap_or("").trim();
        if text.is_empty() {
            continue;
        }
        questions.push(Question {
            id: step["id"].as_str().unwrap_or("").into(),
            header: step["header"].as_str().unwrap_or("").trim().into(),
            text: text.into(),
            detail: step["description"].as_str().unwrap_or("").trim().into(),
            multi: matches!(step["selectionMode"].as_str(), Some("multiple" | "multi" | "multi-select")),
            options,
            answerable: false,
        });
    }
    (!questions.is_empty()).then(|| Ask { call: request_id.into(), title: v["title"].as_str().unwrap_or("").trim().into(), questions })
}

/// The folder of T3 Code.
pub fn root() -> Option<PathBuf> {
    std::env::var_os("T3CODE_HOME").map(PathBuf::from).or_else(|| Some(PathBuf::from(std::env::var_os("USERPROFILE")?).join(".t3")))
}
fn database(root: &Path) -> PathBuf {
    root.join(r"userdata\statev2.sqlite")
}

/// Changes whenever something was written, and costs next to nothing to ask for. `None` when T3 Code has
/// not been used on this computer.
pub fn stamp(root: &Path) -> Option<(u64, SystemTime)> {
    let db = database(root);
    // New entries go to a second file first, which is not there while the program is closed. The time
    // in the folder lags behind, only an open file tells the real one.
    let m = File::open(db.with_extension("sqlite-wal")).or_else(|_| File::open(&db)).ok()?.metadata().ok()?;
    Some((m.len(), m.modified().ok()?))
}

/// Only what has moved in the last days, and of a conversation nothing but its title.
const THREADS: &CStr = c"
SELECT t.thread_id, t.title,
  (SELECT p.title FROM projection_projects p WHERE p.project_id = t.project_id),
  CASE json_extract(t.payload_json, '$.lineage.relationshipToParent')
    WHEN 'subagent' THEN json_extract(t.payload_json, '$.lineage.parentThreadId') END,
  r.run_id, r.status,
  EXISTS (SELECT 1 FROM orchestration_v2_projection_runs q WHERE q.thread_id = t.thread_id AND q.status = 'queued'),
  (SELECT q.kind FROM orchestration_v2_projection_runtime_requests q
    WHERE q.thread_id = t.thread_id AND q.status = 'pending' ORDER BY q.created_at DESC LIMIT 1),
  (SELECT json_extract(p.payload_json, '$.pendingBackgroundTasks') FROM orchestration_v2_projection_provider_threads p
    WHERE p.provider_thread_id = t.active_provider_thread_id)
FROM orchestration_v2_projection_threads t
LEFT JOIN orchestration_v2_projection_runs r ON r.run_id = (
  SELECT l.run_id FROM orchestration_v2_projection_runs l
  WHERE l.thread_id = t.thread_id AND l.status <> 'queued' ORDER BY l.ordinal DESC LIMIT 1)
WHERE t.updated_at > strftime('%Y-%m-%dT%H:%M:%fZ', 'now', '-' || ?1 || ' days')
  AND t.archived_at IS NULL AND t.deleted_at IS NULL";

/// `None` when there is no such database, or one of a version this does not understand.
pub fn read(root: &Path) -> Option<Vec<Row>> {
    let rows = Db::open(&database(root))?.rows(THREADS, 2)?;
    let row = |v: Vec<String>| {
        let [id, title, project, parent, run, status, queued, request, background] = <[String; 9]>::try_from(v).ok()?;
        Some(Row { id, title, project, parent, run, status, queued: queued == "1", request, background })
    };
    rows.into_iter().map(row).collect()
}

/// The address that shows a thread in T3 Code.
pub fn link(root: &Path, thread: &str) -> Option<String> {
    let env = std::fs::read_to_string(root.join(r"userdata\environment-id")).ok()?;
    let e = smooth_core::search::encode;
    Some(format!("t3code://threads/{}/{}", e(env.trim()), e(thread)))
}

fn home() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE").map(PathBuf::from)
}
fn mtime_ns(meta: &std::fs::Metadata) -> Option<u64> {
    meta.modified().ok()?.duration_since(UNIX_EPOCH).ok().map(|d| d.as_nanos() as u64)
}

// ---------------------------------------------------------------- DeepSeek Harness

/// The folder where DeepSeek Harness keeps the projected state of its sessions.
pub fn dsh_root() -> Option<PathBuf> {
    let base = std::env::var_os("DSH_HOME").map(PathBuf::from).or_else(|| home().map(|h| h.join(".dsh")))?;
    let dir = base.join(r"storages\session_projcache\sessions");
    dir.is_dir().then_some(dir)
}
pub fn has_dsh() -> bool {
    dsh_root().is_some()
}

/// One agent per recent DeepSeek Harness session: an open turn is at work, an active
/// question waits for the user, and anything else that has already run is done.
pub fn dsh_agents() -> Vec<Agent> {
    let Some(dir) = dsh_root() else { return vec![] };
    let Ok(entries) = std::fs::read_dir(&dir) else { return vec![] };
    let now = SystemTime::now();
    let mut found: Vec<(u64, Agent)> = vec![];
    for e in entries.flatten() {
        let path = e.path();
        if path.extension().and_then(|s| s.to_str()) != Some("json") {
            continue;
        }
        let Ok(meta) = std::fs::metadata(&path) else { continue };
        let Ok(mtime) = meta.modified() else { continue };
        if now.duration_since(mtime).map_or(true, |d| d.as_secs() > 3 * 24 * 3600) {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&path) else { continue };
        let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) else { continue };
        let rec = &v["record"];
        let rows = &rec["rows"];
        let id = path.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_string();
        if id.is_empty() {
            continue;
        }
        let last_turn = rows["turnBoundary"]["val"]["lastTurn"].as_i64().unwrap_or(0);
        let open_turn = rows["turnBoundary"]["val"]["openTurnStartSeq"].as_i64();
        let turn_open = rows["approvalState"]["val"]["turnOpen"].as_bool().unwrap_or(false);
        let active = rows["userQuestions"]["val"]["questions"]["active"].as_array().map_or(0, |a| a.len());
        let claim = rows["inbox"]["val"]["claim"]["pending"].as_array().map_or(0, |a| a.len());
        let queue = rows["inbox"]["val"]["queues"]["next-turn"].as_array().map_or(0, |a| a.len())
            + rows["inbox"]["val"]["queues"]["next-step"].as_array().map_or(0, |a| a.len());
        let title = rows["title"]["val"].as_str().unwrap_or("").trim().to_string();
        if title.is_empty() && !turn_open && open_turn.is_none() && active == 0 && last_turn == 0 {
            continue;
        }
        let phase = if active > 0 {
            Phase::Question
        } else if turn_open || open_turn.is_some() || claim > 0 || queue > 0 {
            Phase::Working
        } else {
            Phase::Done
        };
        let cwd = rec["identity"]["cwd"].as_str().unwrap_or("");
        let project = Path::new(cwd).file_name().and_then(|s| s.to_str()).unwrap_or(cwd).to_string();
        let title = if title.is_empty() { id.trim_start_matches("session-").chars().take(8).collect::<String>() } else { title };
        let run = format!("{last_turn}-{}", open_turn.unwrap_or(0));
        let age = now.duration_since(mtime).map(|d| d.as_nanos() as u64).unwrap_or(u64::MAX);
        let mut agent = Agent::new(Source::Dsh, &id, &title, &project, &run, phase);
        agent.asks = dsh_asks(rows);
        agent.progress = dsh_progress(rows, turn_open || open_turn.is_some());
        agent.timeline = dsh_timeline(rows);
        found.push((age, agent));
    }
    found.sort_by_key(|x| x.0);
    found.into_iter().take(24).map(|x| x.1).collect()
}

// ---------------------------------------------------------------- MiniMax Code

fn minimax_db() -> Option<PathBuf> {
    home().map(|h| h.join(r".minimax\v2\sqlite\runtime-state.sqlite")).filter(|p| p.is_file())
}
pub fn has_minimax() -> bool {
    minimax_db().is_some()
}

/// Sessions that moved in the last three days, with their last settled outcome.
const MM_SESSIONS: &CStr = c"
SELECT s.session_id, COALESCE(s.title,''), COALESCE(s.workspace_dir,''), COALESCE(s.status,''),
       COALESCE(s.parent_session_id,''), COALESCE(s.session_kind,''), COALESCE(s.archived,0),
       COALESCE(s.visibility,''), COALESCE(a.terminal_outcome,''), COALESCE(a.turn_id,''),
       COALESCE(a.turn_sequence,0)
FROM local_runtime_sessions s
LEFT JOIN local_runtime_session_agent_state a ON a.session_id = s.session_id
WHERE s.updated_at_ms > (CAST(strftime('%s','now') AS INTEGER) * 1000 - 259200000)
ORDER BY s.updated_at_ms DESC LIMIT 400";
const MM_PENDING: &CStr = c"
SELECT request_id, session_id, request_json FROM questionnaire_requests
WHERE answered_at IS NULL AND dismissed_at IS NULL
  AND COALESCE(status,'') NOT IN ('answered','expired','dismissed','canceled','cancelled','failed')
ORDER BY created_at ASC";

struct MmRow {
    id: String,
    title: String,
    workspace: String,
    status: String,
    parent: String,
    kind: String,
    archived: String,
    visibility: String,
    outcome: String,
    turn: String,
    seq: String,
}

fn mm_phase(r: &MmRow, waiting: bool) -> Phase {
    if waiting {
        return Phase::Question;
    }
    match r.status.as_str() {
        "running" | "working" | "busy" | "streaming" | "processing" | "pending" | "waiting" => Phase::Working,
        "failed" | "error" => Phase::Failed,
        "aborted" | "canceled" | "cancelled" => Phase::Idle,
        _ => match r.outcome.as_str() {
            "completed" | "success" | "done" => Phase::Done,
            "failed" | "error" => Phase::Failed,
            "aborted" | "canceled" | "cancelled" => Phase::Idle,
            _ => Phase::Idle,
        },
    }
}

/// Top-level conversations of MiniMax Code. A helper that waits makes its conversation
/// wait; a helper that is still at work keeps it at work. Helpers themselves are not
/// listed, for their work is part of the conversation that started them.
pub fn minimax_agents() -> Vec<Agent> {
    let Some(path) = minimax_db() else { return vec![] };
    let Some(db) = Db::open(&path) else { return vec![] };
    let sessions = db.rows(MM_SESSIONS, 0).unwrap_or_default();
    let pending_rows = db
        .rows(MM_PENDING, 0)
        .unwrap_or_default();
    let mut pending: HashMap<String, Vec<Ask>> = HashMap::new();
    let mut pending_ids: HashSet<String> = HashSet::new();
    for r in pending_rows {
        let Ok([request_id, session_id, raw]) = <[String; 3]>::try_from(r) else { continue };
        pending_ids.insert(session_id.clone());
        if let Some(ask) = mm_ask(&request_id, &raw) {
            pending.entry(session_id).or_default().push(ask);
        }
    }
    let mut rows: Vec<MmRow> = vec![];
    for r in sessions {
        let Ok([id, title, workspace, status, parent, kind, archived, visibility, outcome, turn, seq]) =
            <[String; 11]>::try_from(r)
        else {
            continue;
        };
        rows.push(MmRow { id, title: title.trim().to_string(), workspace, status, parent, kind, archived, visibility, outcome, turn, seq });
    }
    let mut agents: Vec<Agent> = vec![];
    let mut top: HashMap<String, usize> = HashMap::new();
    for r in rows.iter().filter(|r| r.parent.is_empty() && r.archived == "0" && r.visibility != "hidden" && r.kind != "task") {
        let phase = mm_phase(r, pending_ids.contains(&r.id));
        if r.title.is_empty() && !matches!(phase, Phase::Working | Phase::Question) {
            continue;
        }
        let title = if r.title.is_empty() { r.id.chars().rev().take(8).collect::<String>() } else { r.title.clone() };
        let project = Path::new(&r.workspace).file_name().and_then(|s| s.to_str()).unwrap_or("").to_string();
        let run = if r.turn.is_empty() { r.seq.clone() } else { r.turn.clone() };
        top.insert(r.id.clone(), agents.len());
        let mut agent = Agent::new(Source::Minimax, &r.id, &title, &project, &run, phase);
        agent.asks = pending.get(&r.id).cloned().unwrap_or_default();
        agent.progress = Progress { turn: r.seq.parse().unwrap_or(0), ..Default::default() };
        agents.push(agent);
    }
    for child in rows.iter().filter(|r| !r.parent.is_empty()) {
        let ph = mm_phase(child, pending_ids.contains(&child.id));
        if !ph.waits() && ph != Phase::Working {
            continue;
        }
        let mut root = child.parent.clone();
        for _ in 0..16 {
            match rows.iter().find(|r| r.id == root) {
                Some(p) if !p.parent.is_empty() => root = p.parent.clone(),
                _ => break,
            }
        }
        if let Some(&i) = top.get(&root) {
            if let Some(asks) = pending.get(&child.id) {
                agents[i].asks.extend(asks.iter().cloned());
            }
            if ph.waits() {
                if !agents[i].phase.waits() {
                    agents[i].phase = ph;
                }
            } else if matches!(agents[i].phase, Phase::Idle | Phase::Done) {
                agents[i].phase = Phase::Working;
            }
        }
    }
    agents.truncate(24);
    agents
}

// ---------------------------------------------------------------- WorkBuddy

/// The folder where WorkBuddy keeps its sessions. Only ever read.
pub fn workbuddy_root() -> Option<PathBuf> {
    let base = std::env::var_os("WORKBUDDY_HOME").map(PathBuf::from).or_else(|| home().map(|h| h.join(".workbuddy")))?;
    base.join("workbuddy.db").is_file().then_some(base)
}
pub fn has_workbuddy() -> bool {
    workbuddy_root().is_some()
}

/// Conversations that moved in the last three days. A deleted one carries a time, or `-1` when
/// it only ever lived in the cloud; an automation is not somebody the user is waiting on.
const WB_SESSIONS: &CStr = c"
SELECT s.id, COALESCE(s.custom_title,''), COALESCE(s.title,''), COALESCE(s.cwd,''), COALESCE(s.status,''),
       COALESCE(s.updated_at,0)
FROM sessions s
WHERE COALESCE(s.deleted_at,0) <= 0
  AND COALESCE(s.is_background_automation,0) = 0
  AND COALESCE(s.released_from_automation_id,'') = ''
  AND COALESCE(s.updated_at,0) > (CAST(strftime('%s','now') AS INTEGER) * 1000 - 259200000)
ORDER BY COALESCE(s.updated_at,0) DESC LIMIT 60";

/// The sessions a running WorkBuddy process works on. A `prewarm` process is not one of them.
fn workbuddy_live(root: &Path) -> HashSet<String> {
    let mut out = HashSet::new();
    let Ok(entries) = std::fs::read_dir(root.join("sessions")) else { return out };
    for e in entries.flatten() {
        let path = e.path();
        if path.extension().and_then(|s| s.to_str()) != Some("json") {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&path) else { continue };
        let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) else { continue };
        if v["kind"].as_str() == Some("prewarm") {
            continue;
        }
        if let Some(id) = v["sessionId"].as_str().filter(|s| !s.is_empty()) {
            out.insert(id.to_string());
        }
    }
    out
}

/// Where the transcript of a session is, by its id. The folder name is the working directory
/// written in a way of its own, so the file is looked for instead of the folder guessed.
fn workbuddy_transcripts(root: &Path) -> HashMap<String, PathBuf> {
    let mut out = HashMap::new();
    let Ok(dirs) = std::fs::read_dir(root.join("projects")) else { return out };
    for d in dirs.flatten() {
        let Ok(files) = std::fs::read_dir(d.path()) else { continue };
        for f in files.flatten() {
            let path = f.path();
            if path.extension().and_then(|s| s.to_str()) != Some("jsonl") {
                continue;
            }
            if let Some(id) = path.file_stem().and_then(|s| s.to_str()) {
                out.insert(id.to_string(), path.clone());
            }
        }
    }
    out
}

/// One question WorkBuddy asked and is still waiting for. It is shown as it is, and answered
/// in WorkBuddy itself: nothing here writes to its database or its transcript.
fn wb_ask(call: &str, arguments: &str) -> Option<Ask> {
    let v = serde_json::from_str::<serde_json::Value>(arguments).ok()?;
    let mut questions = vec![];
    for (i, q) in v["questions"].as_array()?.iter().enumerate() {
        let text = q["question"].as_str().unwrap_or("").trim().to_string();
        if text.is_empty() {
            continue;
        }
        let options = q["options"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|o| {
                        let label = o["label"].as_str()?.trim().to_string();
                        (!label.is_empty()).then(|| OptionItem { label, description: o["description"].as_str().unwrap_or("").trim().to_string() })
                    })
                    .collect()
            })
            .unwrap_or_default();
        questions.push(Question {
            id: format!("{i}"),
            header: q["header"].as_str().unwrap_or("").trim().into(),
            text,
            detail: String::new(),
            options,
            multi: q["multiSelect"].as_bool().unwrap_or(false),
            answerable: false,
        });
    }
    (!questions.is_empty()).then(|| Ask { call: call.into(), title: String::new(), questions })
}

/// What a transcript says about a conversation: the questions still open, and how far it got.
/// An unknown line is skipped; a file that cannot be read leaves everything at zero.
struct WbScan {
    asks: Vec<Ask>,
    turns: u32,
    steps: u32,
    step: u32,
    pending: u32,
}

fn workbuddy_scan(path: &Path) -> Option<WbScan> {
    let mut reader = BufReader::new(File::open(path).ok()?);
    let mut line = String::new();
    // What was asked for and has not come back yet, in the order it was asked for.
    let mut open: HashMap<String, (String, String)> = HashMap::new();
    let mut order: Vec<String> = vec![];
    let (mut turns, mut steps, mut step) = (0u32, 0u32, 0u32);
    loop {
        line.clear();
        if reader.read_line(&mut line).ok()? == 0 {
            break;
        }
        // Most lines are of no interest here, and a transcript can be long.
        if !line.contains("\"function_call") && !line.contains("\"message\"") {
            continue;
        }
        let Ok(v) = serde_json::from_str::<serde_json::Value>(&line) else { continue };
        match v["type"].as_str() {
            Some("function_call") => {
                let id = v["callId"].as_str().unwrap_or("").to_string();
                if id.is_empty() {
                    continue;
                }
                steps += 1;
                step += 1;
                open.insert(id.clone(), (v["name"].as_str().unwrap_or("").to_string(), v["arguments"].as_str().unwrap_or("").to_string()));
                order.push(id);
            }
            Some("function_call_result") => {
                if let Some(id) = v["callId"].as_str() {
                    open.remove(id);
                }
            }
            Some("message") => {
                if v["role"].as_str() == Some("user") {
                    turns += 1;
                    step = 0;
                }
            }
            _ => {}
        }
    }
    let asks = order
        .iter()
        .filter_map(|id| {
            let (name, arguments) = open.get(id)?;
            (name == "AskUserQuestion").then_some((id, arguments))
        })
        .filter_map(|(id, arguments)| wb_ask(id, arguments))
        .collect::<Vec<_>>();
    Some(WbScan { asks, turns, steps, step, pending: open.len() as u32 })
}

/// What a conversation is doing. `None` when it says it is at work but nothing is behind it
/// any more: a session left that way would otherwise stay at work for good.
fn wb_phase(status: &str, running: bool, fresh: bool, asks: usize) -> Option<Phase> {
    if asks > 0 {
        return (running || fresh).then_some(Phase::Question);
    }
    match status {
        "working" | "running" | "streaming" | "processing" | "pending" | "waiting" => (running || fresh).then_some(Phase::Working),
        "completed" | "done" | "success" => Some(Phase::Done),
        "failed" | "error" => Some(Phase::Failed),
        _ => Some(Phase::Idle),
    }
}

/// One agent per recent WorkBuddy conversation. A question that is still open waits for the
/// user, a conversation its own process is working on is at work, and one that says it is
/// working without a process behind it only counts while it is fresh.
pub fn workbuddy_agents() -> Vec<Agent> {
    let Some(root) = workbuddy_root() else { return vec![] };
    let Some(db) = Db::open(&root.join("workbuddy.db")) else { return vec![] };
    let Some(rows) = db.rows(WB_SESSIONS, 0) else { return vec![] };
    let live = workbuddy_live(&root);
    let transcripts = workbuddy_transcripts(&root);
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0);
    let mut out = vec![];
    for r in rows {
        let Ok([id, custom, title, cwd, status, updated]) = <[String; 6]>::try_from(r) else { continue };
        if id.is_empty() {
            continue;
        }
        let scan = transcripts.get(&id).and_then(|p| workbuddy_scan(p));
        let asks = scan.as_ref().map(|s| s.asks.clone()).unwrap_or_default();
        let running = live.contains(&id);
        let fresh = updated.parse::<i64>().is_ok_and(|t| now - t < 15 * 60_000);
        let Some(phase) = wb_phase(&status, running, fresh, asks.len()) else { continue };
        let title = [custom.trim(), title.trim()].into_iter().find(|t| !t.is_empty()).map(str::to_string).unwrap_or_else(|| id.chars().take(8).collect());
        let project = Path::new(cwd.trim()).file_name().and_then(|s| s.to_str()).unwrap_or("").to_string();
        let turns = scan.as_ref().map(|s| s.turns).unwrap_or(0);
        let mut agent = Agent::new(Source::WorkBuddy, &id, &title, &project, &turns.to_string(), phase);
        agent.asks = asks;
        if let Some(s) = &scan {
            agent.progress = Progress { turns: s.turns, turn: s.turns, steps: s.steps, step: s.step, pending: s.pending };
        }
        out.push(agent);
        if out.len() == 24 {
            break;
        }
    }
    out
}

// ---------------------------------------------------------------- WorkBuddy usage

/// How full the context of each conversation of the last week is, newest first. What is left of
/// the plan itself sits behind the login of the account, so it is not guessed here.
const WB_USAGE: &CStr = c"
SELECT s.id, COALESCE(s.custom_title,''), COALESCE(s.title,''), u.used, u.size, COALESCE(u.updated_at,0)
FROM session_usage u
JOIN sessions s ON s.id = u.session_id
WHERE COALESCE(s.deleted_at,0) <= 0
  AND COALESCE(s.is_background_automation,0) = 0
  AND COALESCE(s.released_from_automation_id,'') = ''
  AND u.used > 0 AND u.size > 0
  AND COALESCE(u.updated_at,0) > (CAST(strftime('%s','now') AS INTEGER) * 1000 - 604800000)
ORDER BY COALESCE(u.updated_at,0) DESC LIMIT 5";

/// A window for every conversation, under its own name, and when the newest one was written down.
/// A conversation has no clock of its own: nothing here says when it starts over.
fn wb_windows(rows: Vec<Vec<String>>) -> (Vec<Window>, i64) {
    let mut out: Vec<Window> = vec![];
    let mut seen = 0;
    for r in rows {
        let Ok([id, custom, title, used, size, updated]) = <[String; 6]>::try_from(r) else { continue };
        let (Ok(used), Ok(size)) = (used.parse::<f32>(), size.parse::<f32>()) else { continue };
        if id.is_empty() || used <= 0.0 || size <= 0.0 {
            continue;
        }
        let label = [custom.trim(), title.trim()].into_iter().find(|t| !t.is_empty()).map(str::to_string).unwrap_or_else(|| id.chars().take(8).collect());
        // Two conversations of one name could not be told apart.
        if out.iter().any(|w| w.label == label) {
            continue;
        }
        out.push(Window { label, used: (used / size * 100.0).clamp(0.0, 100.0), resets_at: 0, length: 0 });
        seen = seen.max(updated.parse::<i64>().unwrap_or(0) / 1000);
    }
    (out, seen)
}

/// One account: a bar for every conversation of the last week, named after it. Only what
/// WorkBuddy wrote down itself is read; the database is never written to.
pub fn workbuddy_plans() -> Vec<Plan> {
    let Some(root) = workbuddy_root() else { return vec![] };
    let Some(db) = Db::open(&root.join("workbuddy.db")) else { return vec![] };
    let Some(rows) = db.rows(WB_USAGE, 0) else { return vec![] };
    let (windows, seen) = wb_windows(rows);
    (!windows.is_empty())
        .then(|| Plan { id: "workbuddy".into(), name: "WorkBuddy".into(), maker: "WorkBuddy".into(), windows, seen, spare: 0 })
        .into_iter()
        .collect()
}

// ---------------------------------------------------------------- all sources

fn mix(h: u64, v: u64) -> u64 {
    (h ^ v).wrapping_mul(0x100000001b3)
}

/// A cheap number that changes whenever any of the three programs writes down agent news.
pub fn all_stamp() -> Option<u64> {
    let mut h: u64 = 0xcbf29ce484222325;
    let mut any = false;
    if let Some(root) = root() {
        if let Some((len, mtime)) = stamp(&root) {
            any = true;
            h = mix(h, len);
            h = mix(h, mtime.duration_since(UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(0));
        }
    }
    if let Some(dir) = dsh_root() {
        if let Ok(entries) = std::fs::read_dir(&dir) {
            let (mut count, mut sum, mut max) = (0u64, 0u64, 0u64);
            for e in entries.flatten() {
                if e.path().extension().and_then(|s| s.to_str()) != Some("json") {
                    continue;
                }
                if let Ok(meta) = e.metadata() {
                    if let Some(m) = mtime_ns(&meta) {
                        count += 1;
                        sum = sum.wrapping_add(meta.len());
                        max = max.max(m);
                    }
                }
            }
            if count > 0 {
                any = true;
                h = mix(h, count);
                h = mix(h, sum);
                h = mix(h, max);
            }
        }
    }
    if let Some(db) = minimax_db() {
        if let Ok(meta) = std::fs::metadata(&db) {
            any = true;
            h = mix(h, meta.len());
            h = mix(h, mtime_ns(&meta).unwrap_or(0));
        }
        if let Ok(meta) = std::fs::metadata(format!("{}-wal", db.to_string_lossy())) {
            h = mix(h, meta.len());
            h = mix(h, mtime_ns(&meta).unwrap_or(0));
        }
    }
    if let Some(root) = workbuddy_root() {
        let db = root.join("workbuddy.db");
        for path in [db.clone(), PathBuf::from(format!("{}-wal", db.to_string_lossy()))] {
            if let Ok(meta) = std::fs::metadata(&path) {
                any = true;
                h = mix(h, meta.len());
                h = mix(h, mtime_ns(&meta).unwrap_or(0));
            }
        }
        // The questions and the steps are in the transcripts, and what runs is in the session files.
        for dir in ["projects", "sessions"] {
            let (mut count, mut sum, mut max) = (0u64, 0u64, 0u64);
            let mut note = |meta: &std::fs::Metadata| {
                if let Some(m) = mtime_ns(meta) {
                    count += 1;
                    sum = sum.wrapping_add(meta.len());
                    max = max.max(m);
                }
            };
            if let Ok(entries) = std::fs::read_dir(root.join(dir)) {
                for e in entries.flatten() {
                    let path = e.path();
                    if path.is_dir() {
                        if let Ok(files) = std::fs::read_dir(&path) {
                            for f in files.flatten() {
                                if let Ok(meta) = f.metadata() {
                                    note(&meta);
                                }
                            }
                        }
                    } else if let Ok(meta) = e.metadata() {
                        note(&meta);
                    }
                }
            }
            if count > 0 {
                any = true;
                h = mix(h, count);
                h = mix(h, sum);
                h = mix(h, max);
            }
        }
    }
    any.then_some(h)
}

/// Where a click on an agent goes. T3 Code opens the exact thread; DeepSeek Harness
/// and MiniMax Code bring their window to the front; WorkBuddy opens the conversation
/// through the address its own notifications use.
pub fn open_link(id: &str) -> Option<String> {
    if let Some(thread) = id.strip_prefix(Source::T3.prefix()) {
        return root().and_then(|r| link(&r, thread));
    }
    if id.starts_with(Source::Dsh.prefix()) {
        return Some("dsh://open".into());
    }
    if id.starts_with(Source::Minimax.prefix()) {
        return Some("minimax-cn://open".into());
    }
    if let Some(session) = id.strip_prefix(Source::WorkBuddy.prefix()).filter(|s| !s.is_empty()) {
        return Some(format!("workbuddy://chat/{}", smooth_core::search::encode(session)));
    }
    None
}

// ---------------------------------------------------------------- answering the Harness

fn dsh_home() -> Option<PathBuf> {
    std::env::var_os("DSH_HOME").map(PathBuf::from).or_else(|| home().map(|h| h.join(".dsh")))
}

/// The browser-session signing key the Harness keeps in its credentials file. It
/// is only ever used in memory to sign a short-lived loopback cookie.
fn dsh_secret() -> Option<Vec<u8>> {
    let text = std::fs::read_to_string(dsh_home()?.join(".credentials.yaml")).ok()?;
    let mut inside = false;
    let mut indent = 0usize;
    for line in text.lines() {
        let trim = line.trim();
        if !inside {
            if trim == "client-connection/browser-session:" {
                inside = true;
                indent = line.len() - line.trim_start().len();
            }
            continue;
        }
        if trim.is_empty() {
            continue;
        }
        if line.len() - line.trim_start().len() <= indent {
            break;
        }
        if let Some(rest) = trim.strip_prefix("secret:") {
            let raw = rest.trim().trim_matches(|c| c == '\'' || c == '"');
            let secret = crate::util::base64url_decode(raw)?;
            return (secret.len() == 32).then_some(secret);
        }
    }
    None
}

fn uuid4() -> Option<String> {
    let mut b = crate::util::random_bytes(16)?;
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    let hex: Vec<String> = b.iter().map(|x| format!("{x:02x}")).collect();
    Some(format!("{}-{}-{}-{}-{}", hex[..4].concat(), hex[4..6].concat(), hex[6..8].concat(), hex[8..10].concat(), hex[10..].concat()))
}

fn dsh_cookie(secret: &[u8], authority: &str) -> Option<String> {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_millis() as u64;
    let payload = serde_json::json!({
        "version": 1,
        "authority": authority,
        "issuedAt": now,
        "expiresAt": now + 600_000,
        "deviceKind": "browser",
        "nonce": crate::util::base64url(&crate::util::random_bytes(16)?),
    });
    let body = crate::util::base64url(&serde_json::to_vec(&payload).ok()?);
    let signature = crate::util::hmac_sha256(secret, body.as_bytes())?;
    let name = format!("dsh-auth-{}", crate::util::base64url(&crate::util::sha256_raw(authority.as_bytes())?));
    Some(format!("{name}=v1.{body}.{}", crate::util::base64url(&signature)))
}

fn dsh_rpc(secret: &[u8], port: u16, method: &str, args: &serde_json::Value) -> Result<serde_json::Value, String> {
    let authority = format!("127.0.0.1:{port}");
    let cookie = dsh_cookie(secret, &authority).ok_or_else(|| "could not sign a local session".to_string())?;
    let rpc_id = uuid4().ok_or_else(|| "could not make an RPC id".to_string())?;
    let request = serde_json::json!({
        "type": "client-request",
        "rpcId": rpc_id,
        "method": method,
        "payload": { "args": args },
    });
    let headers = format!("content-type: application/json\r\naccept: application/json\r\ncookie: {cookie}\r\n");
    let text = crate::web::post_local(&format!("http://{authority}/api/{method}"), &headers, &serde_json::to_vec(&request).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    let answer: serde_json::Value = serde_json::from_str(&text).map_err(|_| "the Harness answered with something else".to_string())?;
    if answer["type"].as_str() != Some("server-response") || answer["rpcId"].as_str() != Some(rpc_id.as_str()) {
        return Err("the local answer did not match its request".into());
    }
    Ok(answer["result"].clone())
}

/// Send a complete answer batch to the Harness' local API. The Harness signs
/// browser sessions with the key in the same credentials file it already reads.
/// Returns `false` when the question is no longer a continued question.
pub fn dsh_answer(agent_id: &str, call_id: &str, answer: &serde_json::Value) -> Result<bool, String> {
    let secret = dsh_secret().ok_or_else(|| "DeepSeek Harness' local signing key was not found".to_string())?;
    let args = serde_json::json!({ "agentId": agent_id, "callId": call_id, "answer": answer });
    let mut last = "DeepSeek Harness is not running its local API".to_string();
    // Desktop normally uses 61301 and steps up when that port is taken. Only a
    // matching server-response counts, so other local services are ignored.
    for port in 61301..=61320u16 {
        match dsh_rpc(&secret, port, "userQuestions/answer", &args) {
            Ok(result) => {
                if result["ok"].as_bool() == Some(true) {
                    return Ok(result["value"].as_bool().unwrap_or(false));
                }
                let code = result["error"]["code"].as_str().unwrap_or("error");
                let message = result["error"]["message"].as_str().unwrap_or("the Harness refused the answer");
                return Err(format!("{code}: {message}"));
            }
            Err(e) => last = e,
        }
    }
    Err(last)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_question_of_workbuddy_is_shown_but_not_answered_here() {
        let raw = r#"{"questions":[{"question":"Which one?","header":"Pick","multiSelect":true,"options":[{"label":"A","description":"first"},{"label":"  ","description":"blank"},{"label":"B"}]}]}"#;
        let ask = wb_ask("call-1", raw).unwrap();
        assert_eq!((ask.call.as_str(), ask.questions.len()), ("call-1", 1));
        let q = &ask.questions[0];
        assert_eq!((q.header.as_str(), q.text.as_str(), q.multi, q.answerable), ("Pick", "Which one?", true, false));
        assert_eq!(q.options.iter().map(|o| (o.label.as_str(), o.description.as_str())).collect::<Vec<_>>(), [("A", "first"), ("B", "")]);
        assert!(wb_ask("call-2", r#"{"questions":[]}"#).is_none());
        assert!(wb_ask("call-3", r#"{"questions":[{"header":"No question"}]}"#).is_none());
        assert!(wb_ask("call-4", "not json").is_none());
    }

    #[test]
    fn work_is_only_work_while_something_is_behind_it() {
        assert_eq!(wb_phase("working", true, false, 0), Some(Phase::Working));
        assert_eq!(wb_phase("working", false, true, 0), Some(Phase::Working));
        assert_eq!(wb_phase("running", true, false, 0), Some(Phase::Working));
        assert_eq!(wb_phase("working", false, false, 0), None, "nothing is behind it any more");
        assert_eq!(wb_phase("working", false, false, 1), None);
        assert_eq!(wb_phase("working", true, false, 2), Some(Phase::Question));
        assert_eq!(wb_phase("working", false, true, 1), Some(Phase::Question));
        assert_eq!(wb_phase("completed", false, false, 0), Some(Phase::Done));
        assert_eq!(wb_phase("failed", false, false, 0), Some(Phase::Failed));
        assert_eq!(wb_phase("active", false, false, 0), Some(Phase::Idle));
        assert_eq!(wb_phase("something else", false, false, 0), Some(Phase::Idle));
    }

    #[test]
    fn an_open_question_is_one_without_its_answer() {
        let dir = std::env::temp_dir().join(format!("smooth-wb-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("session.jsonl");
        let line = |v: serde_json::Value| format!("{v}\n");
        let text: String = [
            line(serde_json::json!({"type": "message", "role": "user", "content": []})),
            line(serde_json::json!({"type": "function_call", "name": "Bash", "callId": "a", "arguments": "{}"})),
            line(serde_json::json!({"type": "function_call_result", "name": "Bash", "callId": "a", "status": "completed"})),
            line(serde_json::json!({"type": "function_call", "name": "AskUserQuestion", "callId": "b", "arguments": "{\"questions\":[{\"question\":\"Go on?\",\"options\":[{\"label\":\"Yes\"}]}]}"})),
            line(serde_json::json!({"type": "function_call", "name": "AskUserQuestion", "callId": "c", "arguments": "{\"questions\":[{\"question\":\"And?\",\"options\":[{\"label\":\"No\"}]}]}"})),
            line(serde_json::json!({"type": "function_call_result", "name": "AskUserQuestion", "callId": "c", "status": "completed"})),
            "this line is not json at all\n".to_string(),
            line(serde_json::json!({"type": "reasoning", "providerData": {"messageId": "x", "stepSeq": 7}})),
            line(serde_json::json!({"type": "message", "role": "assistant", "content": []})),
            line(serde_json::json!({"type": "function_call", "name": "Read", "callId": "d", "arguments": "{}"})),
        ]
        .concat();
        std::fs::write(&path, text).unwrap();
        let scan = workbuddy_scan(&path).unwrap();
        // One question asked by the user, four calls, two of them still without an answer.
        assert_eq!((scan.turns, scan.steps, scan.step, scan.pending), (1, 4, 4, 2));
        assert_eq!(scan.asks.len(), 1);
        assert_eq!(scan.asks[0].call, "b");
        assert_eq!(scan.asks[0].questions[0].text, "Go on?");
        assert!(workbuddy_scan(&dir.join("no-such.jsonl")).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_click_opens_the_conversation_of_workbuddy() {
        assert_eq!(open_link("workbuddy:23f9788d-c281-4e45-83d2-92584ddaae0f").as_deref(), Some("workbuddy://chat/23f9788d-c281-4e45-83d2-92584ddaae0f"));
        assert_eq!(open_link("workbuddy:a b").as_deref(), Some("workbuddy://chat/a%20b"));
        assert!(open_link("workbuddy:").is_none());
        assert_eq!(open_link("dsh:session-1").as_deref(), Some("dsh://open"));
        assert_eq!(open_link("minimax:1").as_deref(), Some("minimax-cn://open"));
    }

    #[test]
    fn every_conversation_is_a_window_of_its_own() {
        let row = |id: &str, custom: &str, title: &str, used: &str, size: &str, at: &str| vec![id.to_string(), custom.to_string(), title.to_string(), used.to_string(), size.to_string(), at.to_string()];
        let (w, seen) = wb_windows(vec![
            row("abcdef012345", "", "One", "150000", "300000", "1798357249331"),
            row("broken", "", "Not a number", "x", "300000", "0"),
            row("", "", "No id", "1", "2", "0"),
            row("second", "Own name", "Title", "30000", "300000", "1798357228427"),
            row("third", "", "One", "1", "2", "0"),
            row("empty", "", "Nothing used", "0", "300000", "0"),
            row("nameless", "", "  ", "60000", "300000", "1798357000000"),
            vec!["five".into(), "columns".into(), "only".into(), "1".into(), "2".into()],
        ]);
        assert_eq!(w.len(), 3, "a broken, nameless, repeated or empty row is left out");
        assert_eq!(w[0], Window { label: "One".into(), used: 50.0, resets_at: 0, length: 0 });
        assert_eq!((w[1].label.as_str(), w[1].used), ("Own name", 10.0));
        assert_eq!((w[2].label.as_str(), w[2].used), ("nameless", 20.0), "without a name the id stands in");
        assert_eq!(seen, 1798357249);
        assert!(wb_windows(vec![]).0.is_empty());
    }
}
