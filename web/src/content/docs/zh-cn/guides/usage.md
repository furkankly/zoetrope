---
title: 用法与按键
description: 如何让 zoetrope 打开一个实时的 Claude Code、Codex 或 pi 会话或一份保存下来的会话记录，以及拖动进度、镜头和浮层的完整按键表。
---

<!-- translated from guides/usage.md sha256:a072728df929 -->

启动方式只决定**默认值**：打开*什么*，以及*播放头从哪里开始*。
一旦运行起来，无论怎么启动的，拖动进度、跟随、暂停、回到实时都可以用。

## 启动（原生）

```text
zoe                          follow the current project's live session
zoe <dir>                    follow another project's live session
zoe <file.jsonl>             replay a recording from the start, paced (any file of a session)
zoe <id>                     replay a session by id, or a unique prefix of one
zoe <file.jsonl> --follow    open a recording at its live edge instead
zoe <file.jsonl> --speed N   playback speed multiplier (default 8.0)
zoe --provider codex ...     force the format instead of detecting it from the file
zoe --theme light ...        auto (default), dark, light or terminal
zoe inspect <file|id>        print the session tree and exit (no TUI)
```

目标是**文件**时，先整体载入，再持续监视它；目标是**目录**（或者不给参数，即当前项目）时，
找到最新的会话并实时跟随。`--follow` 只改变播放头的起点（实时末端，而不是开头）。

### pi 中的子 agent

pi 本身没有子 agent，由扩展提供。只要扩展把它启动的 agent 的会话记录放在以该会话命名的文件夹里，
zoetrope 就能找到这些 agent；对于 pi-subagents、`@tintinweb/pi-subagents` 和
`@gotgenes/pi-subagents`，它还能读出每个 agent 是如何结束的。其他扩展的 agent
在工作时显示为运行中，安静两分钟后显示为已完成，因为 zoetrope 读到的记录里没有它们的结束。
不保留 agent 会话记录的扩展，就没有可画的内容。omp 自带的 `task` 工具会被完整读取，
包括嵌套的 agent。omp 17.0.0 之前的会话会显示为 pi，并通过路径打开。

## 启动（浏览器）

[浏览器应用](/zh-cn/app/)启动时会进入一个内置的演示。要观看你自己的会话：

- **会话**（Chromium 内核浏览器）：点击**会话**，指向 `~/.claude/projects`（Claude Code）、
  `~/.codex/sessions`（Codex）、`~/.pi/agent/sessions`（pi）或 `~/.omp/agent/sessions`（omp），
  选一个会话，然后实时跟随。zoetrope 会读取这个会话的每个文件，
  再持续监视文件夹中的新动静，包括你选择之后才启动的 agent。
  这和原生应用的“跟随运行中的会话”是同一个流程，基于 File System Access API 实现。不会上传任何东西。
- **会话**（其他浏览器）：同一个按钮会退回到文件夹选择器，所以浏览和回放在任何浏览器中都能用。
  **实时跟随则不行**：没有 File System Access API，浏览器交出的是每个文件不可变的*快照*，
  你选择之后发生的写入永远不会到达。选择器会在你选择之前说明这一点。
  实时跟随需要 Chrome 或 Edge（或原生 TUI）。
- **拖放**一份会话记录（任何浏览器）。拖放只带来你拖进去的东西，而会话记录中没有任何内容指向会话的其他文件，
  所以要把 Claude Code 的 `<uuid>.jsonl` **和**它的 `<uuid>/` 文件夹一起拖进来，才能得到子 agent 和工作流；
  把 Codex 的根 `rollout-*.jsonl` 和它的子 agent 的 rollout 一起拖进来（如果这个线程被回退过，还要带上它接着写入的、名为 `…_<id>.jsonl` 的后续 rollout，否则回退之后的内容都看不到）；
  或者把 pi 或 omp 会话的 `<time>_<id>.jsonl` 和以它命名的文件夹一起拖进来。
  只拖入根文件，你只会得到主 agent；zoetrope 会明确说出来，而不是假装这个会话没有子 agent。

## 启动（Herdr 中）

[Herdr](https://herdr.dev) 在窗格中运行编程 agent，并且知道每个窗格里是哪个会话。
`herdr-plugin/` 中的插件会向它询问当前聚焦的窗格，然后用那个会话启动 `zoe`，
所以不需要查找或指定任何东西：

```bash
herdr integration install claude          # and/or codex, pi, omp, so Herdr learns sessions
herdr plugin install furkankly/zoetrope/herdr-plugin
herdr plugin action invoke setup-keys --plugin furkankly.zoetrope
```

之后在 agent 窗格中按 `prefix+shift+z`，图就会覆盖在窗格上打开，实时跟随，再按一次就关闭。
Herdr 通过 `herdr integration install` 添加的东西得知会话（Claude Code 和 Codex 是 `SessionStart` hook，
pi 和 omp 是一个扩展），它在会话开始时报告会话，
所以安装时已经在运行的会话需要重新启动一次，Herdr 才能叫出它的名字。

## 按键

| 按键 | 操作 |
| --- | --- |
| <kbd>space</kbd> | 播放 / 暂停（从播放头处继续） |
| <kbd>[</kbd> / <kbd>]</kbd> | 跳到上一个 / 下一个提示词阶段 |
| <kbd>End</kbd> / <kbd>g</kbd> | 跳到实时末端 |
| <kbd>s</kbd> | 切换跳过空闲间隔（压缩空档 ↔ 真实时间） |
| 鼠标拖动 | 沿进度条定位 |
| <kbd>o</kbd> / <kbd>f</kbd> | 镜头：总览 / 跟随 |
| <kbd>r</kbd> | 重新布局（整理图） |
| 方向键 / <kbd>Tab</kbd> / <kbd>shift-Tab</kbd> | 在 agent 之间移动 |
| <kbd>h</kbd> <kbd>j</kbd> <kbd>k</kbd> <kbd>l</kbd> | 平移图 |
| <kbd>+</kbd> / <kbd>-</kbd> / <kbd>0</kbd> | 放大 / 缩小 / 复位 |
| <kbd>c</kbd> | 以选中的 agent 为中心 |
| 点击 | 打开 agent 的详情面板 |
| <kbd>j</kbd> / <kbd>k</kbd> / <kbd>PgUp</kbd> / <kbd>PgDn</kbd> | 滚动详情面板 |
| <kbd>&lt;</kbd> / <kbd>&gt;</kbd> | 加宽 / 收窄详情面板；收到最窄后再按会隐藏它，agent 仍保持选中 |
| 拖动面板边缘 | 调整详情面板宽度 |
| <kbd>i</kbd> | 会话信息浮层 |
| <kbd>?</kbd> | 帮助浮层 |
| <kbd>L</kbd> | 下一种语言（English、简体中文） |
| <kbd>t</kbd> | 下一个主题（dark、light、terminal） |
| <kbd>esc</kbd> | 关闭浮层 / 取消选择 |
| <kbd>q</kbd> / <kbd>ctrl-c</kbd> | 退出（原生） |

选中 agent 时 <kbd>j</kbd> / <kbd>k</kbd> 滚动详情面板，否则用来平移图。面板打开时占窗口的 70%，最多 100 列。

### 语言

界面支持英文和简体中文。原生应用启动时使用系统语言：`LC_ALL`、`LC_MESSAGES` 和 `LANG`
中第一个设置了的变量；`ZOE_LANG=zh`（或 `en`）只为 zoe 指定语言。浏览器应用和这个网站的其他部分一样，
每种语言各有一个页面：英文版 [`/app`](/app/)，中文版 [`/zh-cn/app`](/zh-cn/app/)。
在两个应用中，运行时都可以按 <kbd>L</kbd> 切换；在浏览器中，图周围的页面会随之切换，
地址也会换成那种语言的页面。命令和 `zoe inspect` 保持英文。

### 主题

原生应用启动时会按终端选择深色或浅色。`--theme`（或 `ZOE_THEME`）可以指定主题，运行时按 <kbd>t</kbd> 切换：

- `dark` 和 `light` 是 zoe 自己的颜色，在任何终端里看起来都一样。
- `terminal` 和终端里的其他内容保持一致：使用终端的背景（包括背景图片或半透明）、文字颜色，
  并用配色方案里的黄、绿、红、灰来画 zoe 的强调色和边框，所以 Dracula 下就是 Dracula 风格的 zoe。

设置了 `NO_COLOR` 时，zoe 不使用颜色，除非 `--theme` 或 `ZOE_THEME` 指定了主题。

浏览器应用以深色启动，在 `dark` 和 `light` 之间切换。

### 用鼠标

上面几乎每项操作都有对应的按键，但大多数操作用鼠标更顺手，
而且**拖动进度条只能用鼠标**：它是唯一没有键盘等价操作的交互（按键是一个阶段一个阶段地跳，拖动则是连续定位）。
滚轮缩放也和 <kbd>+</kbd>/<kbd>-</kbd> 不同：它以指针为中心，而不是以视口中心为中心。

拖动空白画布来平移 · 用滚轮在指针处缩放 · 点击 agent 查看它的来历 · 拖动进度条在会话中穿梭。
[首页上有这四种操作的录像](/zh-cn/#)。

## 播放状态

zoetrope 从不存储“模式”。播放状态标记是根据播放头相对于实时末端的位置*推导*出来的：

- **实时：** 跟随末端，新内容正在追加进来。
- **播放：** 按节奏回放，在已缓冲的事件中向前推进。
- **暂停：** 按节奏回放，用 <kbd>space</kbd> 暂停了。
- **回看：** 停在过去，从末端往回拖了。
- **空闲：** 在末端但没有新的动静，比如已经结束或安静下来的会话。

## 会话信息

按 <kbd>i</kbd> 打开会话浮层：模式、权限模式、排队的操作、文件编辑，以及最近的提示词。
这些数据不放在时间线上，只在你需要时显示。同样的数据也可以通过 `zoe inspect <file|id>` 无界面地获取。
