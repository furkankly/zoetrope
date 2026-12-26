// The words of the browser app's page: the bar, dialogs and status line around
// the graph. The graph itself draws from the Rust tables in src/i18n, which the
// wasm build shares with the terminal.
//
// A word that carries a value writes it as `{name}`; one with a count, as
// `{ one, other }`, chosen by the language's plural rules (`{n}` is the count).
// Chinese has no plural forms, so it writes only `other`. Keys in `table.html` may
// hold the tags listed there, as their English does, nothing else. `tables.test.ts` holds every
// language to English's keys, placeholders and tags, to the glossary in
// src/i18n/glossary.zh.json, and to spacing between Chinese and Latin text.
//
// Spacing that's layout stays in the page. What stays English everywhere: the
// engine's own errors, the browser's, provider names, and paths.

import type { Copy, Plural, Table } from './table.ts';

export const en = {
  docTitle: 'zoetrope in the browser: replay Claude Code, Codex and pi sessions',
  docDescription: 'Run zoetrope in your browser: replay a Claude Code or Codex session transcript as a live flow graph, fully locally.',
  loading: 'loading wasm…',
  sessions: 'Sessions',
  sessionsTitle: 'Browse your Claude Code, Codex, pi and omp sessions and replay or follow one live.',
  demo: 'Demo',
  demoTitle: 'Reload the bundled demo session',
  github: 'GitHub ↗',
  drop: 'Drop a session here to replay it: a Claude Code <uuid>.jsonl (with its <uuid>/ folder for subagents), or a Codex rollout-*.jsonl (with its subagents’ rollouts). Or use “Sessions” to browse yours.',
  mobileTitle: 'Built for a bigger screen',
  mobileBody:
    'zoetrope draws a whole Claude Code or Codex session — every agent, its subagents, and each tool call — as one flow graph, which wants more room than a phone has. Open it on a desktop to scrub the timeline, zoom around, and load your own sessions.',
  mobileDismiss: 'Look around anyway',
  close: 'Close',
  pickProject: 'Pick a project',
  pickSession: 'Pick a session',
  pickSessionIn: 'Pick a session · {repo}',
  otherFolder: 'open a different folder…',
  otherFolderTitle: 'Choose a different folder',
  helpTitle: 'Point zoetrope at your sessions',
  helpClaude: 'Claude Code sessions live in',
  helpCodex: 'Codex sessions live in',
  helpPi: 'pi sessions live in',
  helpOmp: 'omp sessions live in',
  copy: 'copy',
  copied: 'copied',
  copyTitle: 'Copy the path',
  helpHidden: "The file dialog won't open a hidden folder for you, so:",
  stepMac: '<b>macOS:</b> press <kbd>⌘</kbd> <kbd>⇧</kbd> <kbd>G</kbd>, paste the path, then <kbd>return</kbd>.',
  stepOther: '<b>Windows / Linux:</b> press <kbd>Ctrl</kbd> <kbd>L</kbd>, or type the path in the location bar.',
  stepPick: 'Pick the <b>projects</b> or <b>sessions</b> folder, or a project or day folder inside one.',
  helpOpen: 'Open the file picker →',
  cancel: 'Cancel',

  statusDemo: 'demo · use “Sessions” to browse your sessions, or drop a transcript',
  openingPicker: 'opening the file picker…',
  scanning: 'scanning for sessions…',
  readingRollouts: 'reading rollouts…',
  opening: 'opening {label}…',
  replaying: 'replaying {what}',
  live: 'live · {what}',
  liveBadge: 'live',
  describe: {
    one: '{label} · {who} · {n} subagent file',
    other: '{label} · {who} · {n} subagent files',
  },
  files: { one: '{n} file', other: '{n} files' },
  mainOnlyClaude: 'replaying {label} · main agent only. Drop its <uuid>/ folder too to see the agents it spawned',
  mainOnlyCodex: 'replaying {label} · main agent only. Drop its subagents’ rollout files too to see the agents it spawned',
  mainOnlyPi: 'replaying {label} · main agent only. Drop the folder named after it too to see the agents it spawned',
  sessionCount: { one: '{n} session', other: '{n} sessions' },
  noLive:
    'This browser can replay a session but not follow one live — it hands over a snapshot of the files, so later writes never arrive. Live-follow needs Chrome or Edge.',

  errOpenFolder: 'Couldn’t open that folder. In the dialog, use ⌘⇧G and go to ~/.claude/projects, ~/.codex/sessions, ~/.pi/agent/sessions or ~/.omp/agent/sessions.',
  errReadFolder: 'Could not read that folder: {error}',
  errNoSessionsThere: 'No Claude Code, Codex, pi or omp sessions there. Pick ~/.claude/projects, ~/.codex/sessions, ~/.pi/agent/sessions, ~/.omp/agent/sessions, or a folder inside one.',
  errNoSessionsInFolder:
    'No Claude Code, Codex, pi or omp sessions in that folder. Choose ~/.claude/projects, ~/.codex/sessions, ~/.pi/agent/sessions, ~/.omp/agent/sessions, or a folder inside one.',
  errNoSessionsIn: 'No sessions in {name}',
  errNoCodexSessions: 'No Codex sessions in that folder.',
  errNoPiSessions: 'No pi or omp sessions in that folder.',
  errOpenSession: 'Failed to open session: {error}',
  errInflate: '{name} is compressed and does not decompress',
  errEngine: 'the engine could not read that',
  errWasm: 'Failed to load the wasm app: {error}',

  unknownTime: 'unknown',
  justNow: 'just now',
  minutesAgo: '{n}m ago',
  hoursAgo: '{n}h ago',
  daysAgo: '{n}d ago',
} satisfies Record<string, string | Plural>;

export type Key = keyof typeof en;

export const zh: Copy<typeof en> = {
  docTitle: '浏览器中的 zoetrope：回放 Claude Code、Codex 和 pi 会话',
  docDescription: '在浏览器中运行 zoetrope：把 Claude Code 或 Codex 的会话记录回放成实时流程图，全程在本地完成。',
  loading: '正在加载 wasm…',
  sessions: '会话',
  sessionsTitle: '浏览你的 Claude Code、Codex、pi 和 omp 会话，回放或实时跟随其中一个。',
  demo: '演示',
  demoTitle: '重新加载内置的演示会话',
  github: 'GitHub ↗',
  drop: '把会话拖到这里即可回放：Claude Code 的 <uuid>.jsonl（连同存放子 agent 的 <uuid>/ 文件夹），或 Codex 的 rollout-*.jsonl（连同其子 agent 的 rollout 文件）。也可以用“会话”浏览你自己的会话。',
  mobileTitle: '为更大的屏幕而设计',
  mobileBody:
    'zoetrope 把整个 Claude Code 或 Codex 会话（每个 agent、它的子 agent 和每次工具调用）画成一张流程图，需要比手机更大的空间。请在电脑上打开，拖动时间线、四处缩放，并加载你自己的会话。',
  mobileDismiss: '仍然看看',
  close: '关闭',
  pickProject: '选择一个项目',
  pickSession: '选择一个会话',
  pickSessionIn: '选择一个会话 · {repo}',
  otherFolder: '打开其他文件夹…',
  otherFolderTitle: '选择其他文件夹',
  helpTitle: '让 zoetrope 找到你的会话',
  helpClaude: 'Claude Code 的会话位于',
  helpCodex: 'Codex 的会话位于',
  helpPi: 'pi 的会话位于',
  helpOmp: 'omp 的会话位于',
  copy: '复制',
  copied: '已复制',
  copyTitle: '复制路径',
  helpHidden: '文件对话框不会替你打开隐藏文件夹，所以：',
  stepMac: '<b>macOS：</b>按 <kbd>⌘</kbd> <kbd>⇧</kbd> <kbd>G</kbd>，粘贴路径，然后按 <kbd>return</kbd>。',
  stepOther: '<b>Windows / Linux：</b>按 <kbd>Ctrl</kbd> <kbd>L</kbd>，或在地址栏中输入路径。',
  stepPick: '选择 <b>projects</b> 或 <b>sessions</b> 文件夹，或其中的某个项目或日期文件夹。',
  helpOpen: '打开文件选择器 →',
  cancel: '取消',

  statusDemo: '演示 · 用“会话”浏览你的会话，或拖入一份会话记录',
  openingPicker: '正在打开文件选择器…',
  scanning: '正在查找会话…',
  readingRollouts: '正在读取 rollout…',
  opening: '正在打开 {label}…',
  replaying: '正在回放 {what}',
  live: '实时 · {what}',
  liveBadge: '实时',
  describe: { other: '{label} · {who} · {n} 个子 agent 文件' },
  files: { other: '{n} 个文件' },
  mainOnlyClaude: '正在回放 {label} · 只有主 agent。把它的 <uuid>/ 文件夹也拖进来，才能看到它启动的 agent',
  mainOnlyCodex: '正在回放 {label} · 只有主 agent。把它的子 agent 的 rollout 文件也拖进来，才能看到它启动的 agent',
  mainOnlyPi: '正在回放 {label} · 只有主 agent。把以它命名的文件夹也拖进来，才能看到它启动的 agent',
  sessionCount: { other: '{n} 个会话' },
  noLive: '这个浏览器可以回放会话，但无法实时跟随：它交出的是文件快照，之后的写入不会到达。实时跟随需要 Chrome 或 Edge。',

  errOpenFolder: '无法打开该文件夹。请在对话框中按 ⌘⇧G，前往 ~/.claude/projects、~/.codex/sessions、~/.pi/agent/sessions 或 ~/.omp/agent/sessions。',
  errReadFolder: '无法读取该文件夹：{error}',
  errNoSessionsThere: '这里没有 Claude Code、Codex、pi 或 omp 会话。请选择 ~/.claude/projects、~/.codex/sessions、~/.pi/agent/sessions、~/.omp/agent/sessions 或其中的某个文件夹。',
  errNoSessionsInFolder: '该文件夹中没有 Claude Code、Codex、pi 或 omp 会话。请选择 ~/.claude/projects、~/.codex/sessions、~/.pi/agent/sessions、~/.omp/agent/sessions 或其中的某个文件夹。',
  errNoSessionsIn: '{name} 中没有会话',
  errNoCodexSessions: '该文件夹中没有 Codex 会话。',
  errNoPiSessions: '该文件夹中没有 pi 或 omp 会话。',
  errOpenSession: '打开会话失败：{error}',
  errInflate: '{name} 已压缩，但无法解压',
  errEngine: '引擎无法读取它',
  errWasm: '加载 wasm 应用失败：{error}',

  unknownTime: '未知',
  justNow: '刚刚',
  minutesAgo: '{n} 分钟前',
  hoursAgo: '{n} 小时前',
  daysAgo: '{n} 天前',
};

export const STRINGS = { en, zh };

/** The table as the tests read every table: its words, which keys hold HTML
 * and which tags, and the words that stay English on purpose or for now. */
export const table: Table<typeof en> = {
  name: 'app',
  strings: STRINGS,
  // The help steps hold keys and folder names in bold.
  html: { stepMac: ['b', 'kbd'], stepOther: ['b', 'kbd'], stepPick: ['b'] },
  sameAsEnglish: { zh: ['github'] },
  pending: { zh: [] },
};
