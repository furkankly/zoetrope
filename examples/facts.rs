//! Read a session through the library, whichever agent wrote it: once folded
//! into zoe's model, and once as the raw facts of its main file.
//!
//! ```sh
//! cargo run --example facts -- assets/claude/demo.jsonl
//! ```

use std::error::Error;

use zoetrope::fact::FactKind;
use zoetrope::provider::{Target, open, text};
use zoetrope::tailer::read_session;

fn main() -> Result<(), Box<dyn Error>> {
    let path = std::env::args().nth(1).ok_or("usage: facts <transcript>")?;
    let session = open(&Target::Path(path.into()), None)?;
    println!("{} session {}", session.provider.name(), session.id);

    let read = read_session(&session, chrono::Utc::now());
    for (path, e) in &read.unread {
        eprintln!("could not read {}: {e}", path.display());
    }
    for id in read.model.spawn_order() {
        let agent = read.model.agent(id).ok_or("an agent in spawn order")?;
        let tools = agent.tool_calls().len();
        println!("  {id}: {}, {tools} tool calls", agent.status_word());
    }

    let root = &session.root;
    let mut stream = root.provider.stream_for(root);
    let (mut started, mut ended) = (0, 0);
    for line in text::read_to_string(&root.path)?.lines() {
        for fact in stream.push(line).map(|s| s.facts).unwrap_or_default() {
            match fact.kind {
                FactKind::ToolStart { .. } => started += 1,
                FactKind::ToolEnd { .. } => ended += 1,
                _ => {}
            }
        }
    }
    println!("main file: {started} tool calls started, {ended} ended");
    Ok(())
}
