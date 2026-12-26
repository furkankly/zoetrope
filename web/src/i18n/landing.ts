// The words of the landing page (src/components/Landing.astro), built once per
// language: `/` in English, `/zh-cn/` in Chinese. Held by tables.test.ts to
// the same rules as the app's words. `{app}` is the browser app's address in
// the page's language.

import type { Copy, Plural, Table } from './table.ts';

const RATATUI = '<a href="https://ratatui.rs" target="_blank" rel="noopener">ratatui</a>';
const RATZILLA = '<a href="https://github.com/ratatui/ratzilla" target="_blank" rel="noopener">ratzilla</a>';

export const en = {
  title: 'zoetrope — watch your Claude Code, Codex and pi agents work',
  description:
    'A terminal UI that visualizes Claude Code, Codex and pi agent sessions as a live flow graph — replay a finished transcript or follow a running one. Zero network IO; nothing leaves your machine.',
  navKeys: 'keys',
  navDocs: 'docs',
  cta: 'open app',
  artLabel: 'A zoetrope flow graph showing a main agent, its subagents, and their live tool activity.',
  heroTitle: 'watch your<br />agents <em>work.</em>',
  heroSub:
    'Claude Code, Codex and pi write a transcript for every session. zoetrope reads it and lays the session out as a graph: which agents ran, and what each one is doing. Watch a live session, or replay a finished one.',
  tryBrowser: '▸ try it in your browser',
  installTui: 'install the TUI',
  fineprint: 'reads the transcripts Claude Code, Codex and pi already write · runs fully local.',
  treeTitle: 'the whole tree',
  treeBody: 'Every agent and the subagents it spawns, on one graph. See who kicked off what, and what each is running now.',
  toolsTitle: 'live tool activity',
  toolsBody: 'See each tool call as an agent makes it, and whether it passed or failed.',
  timeTitle: 'time-travel any session',
  timeBody:
    'Scrub back, pause, jump between prompts, or snap back to live. The timeline is spaced by how busy the session was, not by the clock.',
  provTitle: 'full provenance',
  provBody: 'Click any agent to see why it ran: the prompt that spawned it, and the reasoning behind it.',
  shotOverview: 'the whole session · overview',
  shotOverviewAlt: 'zoetrope replaying a Claude Code session as a flow graph, the whole tree in view',
  capOverview:
    'One agent fans out to four subagents and a review workflow. The timeline fills as it goes — a ✗ marks the test run that failed before it was fixed.',
  shotFollow: 'following the work · live camera',
  shotFollowAlt: 'zoetrope in follow mode, the camera tracking whichever agent is working',
  capFollow:
    'Hand the camera to the action (<kbd>f</kbd>) and it glides to whichever agent just did something, at a readable zoom. This is what watching a live session looks like.',
  shotTour: 'using it · pan, zoom, inspect, scrub',
  shotTourAlt: "Panning, zooming, opening an agent's detail panel, and dragging the scrubber to time-travel",
  shotCodex: 'a Codex session · same app',
  shotCodexAlt:
    "zoetrope replaying a Codex CLI session as a flow graph: the main agent and the four agents it spawned, with an agent's detail panel and the session info overlay",
  capCodex:
    'The same graph from a Codex session: the CLI on the same brief, four agents spawned in parallel, and both layers of every <code>exec</code> call, the program the model wrote and the commands that actually ran.',
  capTour:
    'Click an agent for its provenance — the prompt that spawned it, the reasoning, every tool it ran. Then drag the scrubber to travel back through the session.',
  shotNote: 'The same engine compiles to WebAssembly — <a href="{app}">replay this exact session in your browser</a>, no install.',
  closeTitle: 'see what your agents are doing.',
  openApp: '▸ open the app',
  installTerminal: 'install the terminal app',
  footTagline: 'replay finished runs · follow live ones',
  footBuilt: `built on ${RATATUI} + ${RATZILLA} · MIT`,
} satisfies Record<string, string | Plural>;

export const zh: Copy<typeof en> = {
  title: 'zoetrope：看着你的 Claude Code、Codex 和 pi agent 工作',
  description:
    '一个终端 UI，把 Claude Code、Codex 和 pi 的 agent 会话画成实时流程图：回放已经结束的会话记录，或者跟随运行中的会话。零网络 IO，任何数据都不会离开你的电脑。',
  navKeys: '按键',
  navDocs: '文档',
  cta: '打开应用',
  artLabel: '一张 zoetrope 流程图：主 agent、它的子 agent，以及它们实时的工具活动。',
  heroTitle: '看着你的<br />agent <em>工作。</em>',
  heroSub:
    'Claude Code、Codex 和 pi 会为每个会话写一份记录。zoetrope 读取这份记录，把会话铺开成一张图：运行了哪些 agent，每个 agent 正在做什么。可以实时观看会话，也可以回放已经结束的会话。',
  tryBrowser: '▸ 在浏览器里试试',
  installTui: '安装终端 UI',
  fineprint: '读取 Claude Code、Codex 和 pi 本来就会写下的会话记录 · 完全在本地运行。',
  treeTitle: '完整的树',
  treeBody: '每个 agent 和它启动的子 agent，都在一张图上。看清谁启动了什么，以及每个 agent 当前运行中的工作。',
  toolsTitle: '实时的工具活动',
  toolsBody: 'agent 每发起一次工具调用，你都能立刻看到，还能看到它是成功还是失败。',
  timeTitle: '回溯任意会话',
  timeBody: '往回拖动、暂停、在提示词之间跳转，或者跳回实时。时间线的间距取决于会话有多忙碌，而不是时钟。',
  provTitle: '完整的来历',
  provBody: '点击任意 agent，看它为什么运行：启动它的提示词，以及背后的推理。',
  shotOverview: '整个会话 · 总览',
  shotOverviewAlt: 'zoetrope 把一个 Claude Code 会话回放成流程图，整棵树尽收眼底',
  capOverview: '一个 agent 分出四个子 agent 和一个审查工作流。时间线随之填满，✗ 标出了修复之前失败的那次测试运行。',
  shotFollow: '跟随工作 · 实时镜头',
  shotFollowAlt: '跟随模式下的 zoetrope，镜头追踪正在工作的 agent',
  capFollow:
    '把镜头交给正在发生的事（<kbd>f</kbd>），它会以易读的缩放滑向刚刚有动作的 agent。观看一次实时会话就是这个样子。',
  shotTour: '使用 · 平移、缩放、查看、拖动',
  shotTourAlt: '平移、缩放、打开 agent 的详情面板，以及拖动进度条回溯时间',
  shotCodex: '一个 Codex 会话 · 同一个应用',
  shotCodexAlt: 'zoetrope 把一个 Codex CLI 会话回放成流程图：主 agent 和它启动的四个 agent，以及一个 agent 的详情面板和会话信息浮层',
  capCodex:
    '来自 Codex 会话的同一张图：CLI 接到同样的任务，并行启动了四个 agent，每次 <code>exec</code> 调用的两层都能看到：模型写的程序，以及实际运行的命令。',
  capTour: '点击一个 agent 查看它的来历：启动它的提示词、推理过程，以及它运行的每个工具。然后拖动进度条，回到会话的过去。',
  shotNote: '同一个引擎可以编译成 WebAssembly，<a href="{app}">在浏览器里回放这个会话</a>，无需安装。',
  closeTitle: '看看你的 agent 在做什么。',
  openApp: '▸ 打开应用',
  installTerminal: '安装终端应用',
  footTagline: '回放已结束的运行 · 实时跟随正在进行的运行',
  footBuilt: `基于 ${RATATUI} + ${RATZILLA} 构建 · MIT`,
};

export const STRINGS = { en, zh };

export const table: Table<typeof en> = {
  name: 'landing',
  strings: STRINGS,
  html: { heroTitle: ['br', 'em'], capFollow: ['kbd'], capCodex: ['code'], shotNote: ['a'], footBuilt: ['a'] },
  sameAsEnglish: { zh: [] },
  pending: { zh: [] },
};
