//! Simplified Chinese.
//!
//! First written by CasterWx in #11; carried over here and checked against the
//! glossary below.
//!
//! The glossary below holds one word per idea, used the same everywhere in this
//! table, and a test holds the table to it. Keys (`q`, `esc`, `space`, `tab`)
//! stay as printed on the keyboard. A half-width space separates Chinese from a
//! Latin word, which a test also checks; none goes inside a Chinese phrase.

use super::Strs;

/// English terms and the word this table uses for each, wherever the English
/// says the term (a plural counts). A term kept in Latin letters maps to itself.
/// `every_language_keeps_its_glossary` fails on a text that says the term in
/// English but doesn't use the word, and on a term no text says.
#[cfg(test)]
pub(super) const GLOSSARY: &[(&str, &str)] = &[
    // Kept: what Claude Code and Codex call it, and how Chinese developers say it.
    ("agent", "agent"),
    ("subagent", "子 agent"),
    // Not 直播, which means broadcasting.
    ("live", "实时"),
    ("session", "会话"),
    ("prompt", "提示词"),
    ("tool", "工具"),
    ("tool call", "工具调用"),
    // `tok` is English's short form; Chinese developer writing keeps "token".
    ("tok", "token"),
    ("replay", "回放"),
    ("timeline", "时间线"),
    ("overview", "总览"),
    ("follow", "跟随"),
    ("idle", "空闲"),
    ("running", "运行中"),
    ("done", "已完成"),
    ("failed", "失败"),
    ("pause", "暂停"),
    // A past moment of the session.
    ("history", "回看"),
];

/// Words that read the same as English on purpose.
#[cfg(test)]
pub(super) const SAME_AS_ENGLISH: &[&str] = &["kind_main"];

/// Words waiting for a translation, written in English in the table until then,
/// so a new word can land before its translation does.
#[cfg(test)]
pub(super) const PENDING: &[&str] = &[];

pub const ZH_HANS: Strs = Strs {
    status_active: "活跃",
    status_running: "运行中",
    status_idle: "空闲",
    status_done: "已完成",
    status_failed: "失败",
    status_stopped: "已停止",

    kind_main: "agent",
    kind_subagent: "子 agent",
    kind_group: "工作流",

    badge_live: "实时",
    badge_play: "播放",
    badge_pause: "暂停",
    badge_past: "回看",
    badge_idle: "空闲",
    tag_live: "实时",
    tag_play: "播放",
    tag_paused: "已暂停",
    tag_history: "回看",
    tag_end: "结束",
    clock_format: "%m月%d日 %H:%M:%S",

    untitled: "会话",
    camera_overview: "总览",
    camera_follow: "跟随",
    hint_quit: "退出",
    hint_help: "帮助",
    hint_pause: "暂停",

    help_title: "按键",
    help_close: "? 或 esc 关闭",
    sec_camera: "镜头",
    sec_layout: "布局",
    sec_navigate: "导航",
    sec_viewport: "视口",
    sec_panel: "面板",
    sec_timeline: "时间线",
    sec_pacing: "节奏",
    sec_info: "信息",
    sec_replay: "回放",
    sec_language: "语言",
    sec_quit: "退出",
    sec_status: "状态",
    help_camera: "o 总览 · f 跟随 · 平移/缩放 = 手动",
    help_layout: "r 重新整理图",
    help_navigate: "tab / shift-tab 切换 · ↑↓←→ · 点击选择",
    help_viewport: "h j k l 平移 · + - 缩放 · 0 复位 · c 居中",
    help_panel: "j/k · pgup/pgdn 滚动 · esc 关闭",
    help_timeline_a: "[ ] 按提示词跳转",
    help_timeline_b: "End/g 回到实时 · 拖动定位",
    help_pacing: "s 跳过空闲段（开 = »；关 = 实时）",
    help_info: "i 会话详情（模式、提示词…）",
    help_replay: "space 暂停/继续",
    help_language: "切换",
    help_quit_web: "关闭浏览器标签页",
    help_edges: "绿色连线 = agent 运行中",

    info_title: "会话",
    info_close: "i / esc 关闭",
    info_row_title: "标题",
    info_row_count: "计数",

    panel_tail: "跟随",
    panel_no_detail: "该 agent 暂无详情",
    panel_triggered_by: "触发来源",
    panel_prompt: "提示词",
    panel_thought: "思考",
    panel_tool_calls: "工具调用",
    panel_no_tool_calls: "无工具调用",
    tok: "token",

    counts: |agents, tools| format!("{agents} 个 agent · {tools} 个工具"),
    card_tools: |tools| format!("{tools} 个工具"),
    panel_counts: |tools, tokens| format!("{tools} 个工具 · {tokens} token"),
    duration: |secs| {
        if secs >= 60 {
            format!("{}分{}秒", secs / 60, secs % 60)
        } else {
            format!("{secs}秒")
        }
    },
    started: |clock| format!("开始于 {clock}"),
    log_spawned: |tool| format!("启动 {tool}"),
    log_failed: |tool, summary| match summary {
        Some(s) => format!("{tool} 失败 · {s}"),
        None => format!("{tool} 失败"),
    },
    session_label: |label| {
        Some(match label {
            "mode" => "模式",
            "permission" => "权限",
            "last prompt" => "最近提示词",
            "app" => "应用",
            "version" => "版本",
            "cwd" => "目录",
            // Count nouns, after a number: carry their measure words.
            "queued" => "个排队操作",
            "file edits" => "次文件编辑",
            _ => return None,
        })
    },
};
