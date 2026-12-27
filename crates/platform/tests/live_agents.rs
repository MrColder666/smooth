//! Reads the real files of this PC to check the agent sources can be parsed.
//! Not a unit test of the format: it exists to see live data while developing.
#[test]
fn live_readers() {
    let dsh = smooth_platform::agents::dsh_agents();
    println!("DSH: {} agents", dsh.len());
    for a in dsh.iter().take(8) {
        println!(
            "  {:?} {} | {} | {} | run={} | turn {}/{} step {}/{} | {} asks",
            a.phase, a.source.app(), a.title, a.project, a.run, a.progress.turn, a.progress.turns, a.progress.step, a.progress.steps, a.asks.len()
        );
        for ask in &a.asks {
            println!("    ask {} ({} questions): {}", ask.call, ask.questions.len(), ask.title);
            for q in &ask.questions {
                println!("      q {} answerable={} options={}: {}", q.id, q.answerable, q.options.len(), q.text.chars().take(90).collect::<String>());
            }
        }
    }
    let mm = smooth_platform::agents::minimax_agents();
    println!("MiniMax: {} agents", mm.len());
    for a in mm.iter().take(12) {
        println!("  {:?} {} | {} | {} | run={} | turn {} | {} asks", a.phase, a.source.app(), a.title, a.project, a.run, a.progress.turn, a.asks.len());
        for ask in &a.asks {
            println!("    ask {} ({} questions): {}", ask.call, ask.questions.len(), ask.title);
            for q in &ask.questions {
                println!("      q {} options={}: {}", q.id, q.options.len(), q.text.chars().take(90).collect::<String>());
            }
        }
    }
    let wb = smooth_platform::agents::workbuddy_agents();
    println!("WorkBuddy: {} agents", wb.len());
    for a in wb.iter().take(12) {
        println!(
            "  {:?} {} | {} | {} | run={} | turn {}/{} step {}/{} pending {} | {} asks | link {:?}",
            a.phase,
            a.source.app(),
            a.title,
            a.project,
            a.run,
            a.progress.turn,
            a.progress.turns,
            a.progress.step,
            a.progress.steps,
            a.progress.pending,
            a.asks.len(),
            smooth_platform::agents::open_link(&a.id)
        );
        for ask in &a.asks {
            println!("    ask {} ({} questions)", ask.call, ask.questions.len());
            for q in &ask.questions {
                println!("      q {} answerable={} options={}: {}", q.id, q.answerable, q.options.len(), q.text.chars().take(90).collect::<String>());
            }
        }
    }
    println!("stamp: {:?}", smooth_platform::agents::all_stamp());
    let plans = smooth_platform::agents::workbuddy_plans();
    println!("WorkBuddy usage: {} accounts", plans.len());
    for p in &plans {
        println!("  {} | {} | seen={} | spare={}", p.id, p.maker, p.seen, p.spare);
        for w in &p.windows {
            println!("    window {:?}: {:.1}% resets_at={} length={}", w.label, w.used, w.resets_at, w.length);
        }
    }
    println!("open dsh: {:?}", smooth_platform::agents::open_link("dsh:test"));
    println!("open minimax: {:?}", smooth_platform::agents::open_link("minimax:test"));
    println!("open workbuddy: {:?}", smooth_platform::agents::open_link("workbuddy:test"));
}
