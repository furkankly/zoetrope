//! English, the default and the source every other table translates.

use super::Strs;

pub const EN: Strs = Strs {
    status_active: "active",
    status_running: "running",
    status_idle: "idle",
    status_done: "done",
    status_failed: "failed",
    status_stopped: "stopped",

    kind_main: "agent",
    kind_subagent: "subagent",
    kind_group: "workflow",

    badge_live: "LIVE",
    badge_play: "PLAY",
    badge_pause: "PAUSE",
    badge_past: "PAST",
    badge_idle: "IDLE",
    tag_live: "LIVE",
    tag_play: "play",
    tag_paused: "paused",
    tag_history: "history",
    tag_end: "end",
    clock_format: "%b %d %H:%M:%S",

    untitled: "session",
    camera_overview: "overview",
    camera_follow: "follow",
    hint_quit: "quit",
    hint_help: "help",
    hint_pause: "pause",

    help_title: "keys",
    help_close: "? or esc to close",
    sec_camera: "camera",
    sec_layout: "layout",
    sec_navigate: "navigate",
    sec_viewport: "viewport",
    sec_panel: "panel",
    sec_timeline: "timeline",
    sec_pacing: "pacing",
    sec_info: "info",
    sec_replay: "replay",
    sec_language: "language",
    sec_theme: "theme",
    sec_quit: "quit",
    sec_status: "status",
    help_camera: "o overview · f follow · pan/zoom = manual",
    help_layout: "r rearrange the graph",
    help_navigate: "tab / shift-tab cycle · ↑↓←→ · click select",
    help_viewport: "h j k l pan · + - zoom · 0 reset · c center",
    help_panel: "j/k · pgup/pgdn scroll · esc close",
    help_panel_size: "< wider · > narrower, then hidden · or drag",
    help_timeline_a: "[ ] step prompts",
    help_timeline_b: "End/g live · drag to seek",
    help_pacing: "s skip idle gaps (on = »; off = real-time)",
    help_info: "i session details (mode, prompts, …)",
    help_replay: "space pause/resume",
    help_language: "switch",
    help_theme: "switch",
    theme_dark: "dark",
    theme_light: "light",
    theme_terminal: "terminal",
    theme_plain: "plain",
    help_quit_web: "close the browser tab",
    help_edges: "green edges = agent running",

    info_title: "session",
    info_close: "i / esc to close",
    info_row_title: "title",
    info_row_count: "count",

    panel_tail: "tail",
    panel_no_detail: "no detail for this agent",
    panel_triggered_by: "triggered by",
    panel_prompt: "prompt",
    panel_thought: "thought",
    panel_tool_calls: "tool calls",
    panel_no_tool_calls: "no tool calls",
    tok: "tok",

    counts: |agents, tools| format!("{} · {}", agents_en(agents), tools_en(tools)),
    card_tools: tools_en,
    panel_counts: |tools, tokens| format!("{} · {tokens} tok", tools_en(tools)),
    duration: |secs| {
        if secs >= 60 {
            format!("{}m {}s", secs / 60, secs % 60)
        } else {
            format!("{secs}s")
        }
    },
    started: |clock| format!("started {clock}"),
    log_spawned: |tool| format!("spawned {tool}"),
    log_failed: |tool, summary| match summary {
        Some(s) => format!("{tool} failed · {s}"),
        None => format!("{tool} failed"),
    },
    session_label: |_| None,
};

fn agents_en(n: usize) -> String {
    if n == 1 {
        "1 agent".into()
    } else {
        format!("{n} agents")
    }
}

fn tools_en(n: usize) -> String {
    if n == 1 {
        "1 tool".into()
    } else {
        format!("{n} tools")
    }
}
