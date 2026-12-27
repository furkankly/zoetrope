<!-- translated from README.md sha256:c0c5ed1a34b3 -->

<p align="center">
  <img src="https://raw.githubusercontent.com/furkankly/zoetrope/main/assets/icon.svg" alt="" width="80">
</p>

<h1 align="center">zoetrope</h1>

<p align="center">
  <em>把 Claude Code、Codex 或 pi 会话画成实时流程图，在终端里看，也可以在浏览器里看。</em>
</p>

<p align="center">
  <a href="https://github.com/furkankly/zoetrope/blob/main/README.md">English</a> · 简体中文
</p>

<p align="center">
  <a href="https://crates.io/crates/zoetrope"><img src="https://img.shields.io/crates/v/zoetrope.svg?style=flat&labelColor=121212&color=d7af00&logo=Rust&logoColor=white" alt="crates.io"></a>
  <a href="https://docs.rs/zoetrope"><img src="https://img.shields.io/docsrs/zoetrope?style=flat&labelColor=121212&color=d7af00&logo=docs.rs&logoColor=white" alt="docs.rs"></a>
  <a href="https://crates.io/crates/zoetrope"><img src="https://img.shields.io/crates/d/zoetrope.svg?style=flat&labelColor=121212&color=d7af00" alt="下载量"></a>
  <a href="https://github.com/furkankly/zoetrope/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/furkankly/zoetrope/ci.yml?branch=main&style=flat&labelColor=121212&color=d7af00&logo=GitHub%20Actions&logoColor=white" alt="构建状态"></a>
  <a href="https://crates.io/crates/zoetrope"><img src="https://img.shields.io/crates/msrv/zoetrope?style=flat&labelColor=121212&color=d7af00&label=MSRV" alt="最低支持的 Rust 版本"></a>
</p>

<p align="center">
  <a href="https://zoetrope.furkankly.dev/zh-cn/"><b>zoetrope.furkankly.dev</b></a> · 在浏览器里运行完整的应用，同一份代码编译成 WASM
</p>

<p align="center">
  <img src="https://raw.githubusercontent.com/furkankly/zoetrope/main/assets/zoetrope.svg" alt="画成流程图的会话：主 agent 在上，下面是它启动的子 agent，底部是工具活动的时间线" width="620">
</p>

Claude Code、Codex 和 pi 会为每个会话写一份记录（transcript）。zoetrope 读取这份记录，在终端里把会话画成一张图：
主 agent、它启动的 agent，以及每个 agent 运行的工具，随会话进展实时更新。
指向一个已经结束的会话，它会按会话自己的时间戳回放；指向一个正在运行的会话，它会实时跟随。
它只读，任何数据都不会离开你的电脑。

基于 [ratatui](https://ratatui.rs) 和 [rataflow](https://github.com/furkankly/rataflow) 构建。

![zoetrope 把一个 Claude Code 会话回放成流程图](https://raw.githubusercontent.com/furkankly/zoetrope/main/assets/zoetrope-demo.gif)

## 支持的 agent

| Agent | 会话位置 | 回放 | 实时跟随 | 浏览器 |
| --- | --- | --- | --- | --- |
| [Claude Code](https://claude.com/claude-code) | `~/.claude/projects/` | ✓ | ✓ | ✓ 会话和子 agent |
| [Codex](https://openai.com/codex/) CLI 和桌面应用 | `~/.codex/sessions/`，以及归档会话所在的 `archived_sessions/` | ✓ | ✓ | ✓ 会话和子 agent |
| [pi](https://github.com/earendil-works/pi) | `~/.pi/agent/sessions/` | ✓ | ✓ | ✓ 会话和子 agent |
| [omp](https://omp.sh) | `~/.omp/agent/sessions/`，以及 `omp gc` 归档后的 `archive/sessions/` | ✓ | ✓ | ✓ 会话和子 agent |

zoetrope 可以从会话的任意一个文件读入整个会话，并按内容区分格式，
所以 `zoe <file>` 对这些格式都适用，压缩文件也可以（Codex 的 `.jsonl.zst` rollout、omp 的 `.jsonl.gz` 归档），`zoe <id>` 也能在所有格式中按 id 找到会话。

pi 本身没有子 agent，由扩展提供。zoetrope 完整读取
[pi-subagents](https://www.npmjs.com/package/pi-subagents)、
[@tintinweb/pi-subagents](https://www.npmjs.com/package/@tintinweb/pi-subagents)
和 [@gotgenes/pi-subagents](https://www.npmjs.com/package/@gotgenes/pi-subagents)
的子 agent；其他扩展的 agent 也会画出来，但不知道它们是如何结束的
（[详情](https://zoetrope.furkankly.dev/zh-cn/guides/usage/#pi-中的子-agent)）。

![zoetrope 把一个 Codex CLI 会话回放成流程图](https://raw.githubusercontent.com/furkankly/zoetrope/main/assets/zoetrope-codex.gif)

## 安装

**Homebrew**：macOS 和 Linux

```bash
brew install furkankly/tap/zoetrope
```

**Cargo**：需要 Rust 工具链

```bash
cargo install zoetrope
```

**预编译二进制文件**：不需要工具链。每个
[版本](https://github.com/furkankly/zoetrope/releases)都附带以下平台的压缩包：
macOS（Apple Silicon 和 Intel）、Linux（`musl`，arm64 和 x86_64）以及 Windows
（x86_64）。解压后把 `zoe` 放到你的 `PATH` 中即可。

无论用哪种方式安装，命令都是 `zoe`。也可以从源码构建：

```bash
git clone https://github.com/furkankly/zoetrope
cd zoetrope
cargo build --release
./target/release/zoe
```

完全不想安装：**[在浏览器里试试](https://zoetrope.furkankly.dev/zh-cn/app/)**。
把一份会话记录拖到页面上，就能得到同样的图。

## 在 Herdr 中使用

[Herdr](https://herdr.dev) 是一个为并排运行编程 agent 而设计的终端复用器。
它知道每个窗格里是哪个 agent，以及其中运行的会话 id，所以
[`herdr-plugin/`](https://github.com/furkankly/zoetrope/tree/main/herdr-plugin)
里的插件可以直接在 `zoe` 中打开那个会话，不需要你指定文件或 id。

```bash
herdr integration install claude          # and/or codex, pi, omp, so Herdr learns sessions
herdr plugin install furkankly/zoetrope/herdr-plugin
herdr plugin action invoke setup-keys --plugin furkankly.zoetrope
```

聚焦一个 agent 窗格，按 `prefix+shift+z`。图会覆盖在窗格上打开，实时跟随会话，
再按一次同样的键就会关闭。另外还有分屏和标签页两种打开方式，插件的
[README](https://github.com/furkankly/zoetrope/blob/main/herdr-plugin/README.md)
介绍了这两种方式。

![zoetrope 插件在 Herdr 中把一个 Claude Code 窗格的会话打开成图](https://raw.githubusercontent.com/furkankly/zoetrope/main/assets/zoetrope-herdr.gif)

## 用法

```bash
zoe                          # follow the current project's live session
zoe <dir>                    # follow another project's session
zoe <file.jsonl>             # replay a recording from the start (any file of a session)
zoe <id>                     # replay a session by id, or a unique prefix of one
zoe <file.jsonl> --follow    # open a recording at its live edge
zoe <file.jsonl> --speed N   # playback speed (default 8.0)
zoe --provider codex ...     # one agent only: skip detection for a file, search only it for an id or dir
zoe --theme light ...        # auto (default), dark, light or terminal
zoe inspect <file|id>        # print the session tree and exit (no TUI)
```

给它一个文件，它会读完整份记录，然后继续监视新写入的行。
给它一个目录，或者什么参数都不给，它会找到该项目最新的会话并实时跟随。
无论用哪种方式启动，操作都一样：拖动进度、跟随、暂停、跳回实时。

### 其他文件夹中的会话

zoe 会到 agent 写入的地方去找，读取的变量和设置也与 agent 相同，所以在与 agent
相同的环境中运行 zoe，它就能找到会话。

| Agent | zoe 查找的位置 | 更多文件夹 |
| --- | --- | --- |
| Claude Code | `~/.claude`，或者 `CLAUDE_CONFIG_DIR`，可以在 shell、`~/.claude/settings.json` 或托管设置中设置 | `ZOE_CLAUDE_DIRS`，配置文件夹 |
| Codex | `~/.codex`，或者 `CODEX_HOME` | `ZOE_CODEX_HOMES`，Codex home |
| pi | `~/.pi/agent`，或者 `PI_CODING_AGENT_DIR`、`PI_CODING_AGENT_SESSION_DIR`，或者它的设置中的 `sessionDir` | `ZOE_PI_SESSION_DIRS`，会话文件夹 |
| omp | `~/.omp/agent` 及其 profile，或者同样这两个变量，或者 `PI_CONFIG_DIR`、`XDG_DATA_HOME` 把它移到的地方 | `ZOE_OMP_SESSION_DIRS`，会话文件夹 |

如果你的会话分布在多个地方，比如一个工作账号和一个个人账号，
把额外的文件夹列出来，zoe 也会搜索它们。文件夹之间用 `:` 分隔（Windows 上用 `;`），和 `PATH` 一样：

```bash
export ZOE_CLAUDE_DIRS="$HOME/.claude-work:$HOME/.claude-personal"
```

如果一个 id 在两个文件夹中都匹配到会话，zoe 会列出两个路径，你可以用 `zoe <file>` 打开想要的那个。
`zoe inspect` 会打印它读取的文件。

### 本地化

zoe 支持英文和简体中文。启动时使用系统语言，`ZOE_LANG=zh`（或 `en`）只为 zoe 指定语言，
运行时按 `L` 切换，浏览器应用里也一样。本 README 有
[英文原版](https://github.com/furkankly/zoetrope/blob/main/README.md)。

### 主题

zoe 启动时会按终端选择深色或浅色。`--theme`（或 `ZOE_THEME`）可以指定主题，运行时按 `t` 切换：

- `dark` 和 `light` 是 zoe 自己的颜色，在任何终端里看起来都一样。
- `terminal` 和终端里的其他内容保持一致：使用终端的背景（包括背景图片或半透明）、文字颜色，
  并用配色方案里的黄、绿、红、灰来画 zoe 的强调色和边框，所以 Dracula 下就是 Dracula 风格的 zoe。

设置了 `NO_COLOR` 时，zoe 不使用颜色，除非 `--theme` 或 `ZOE_THEME` 指定了主题。

同一个引擎也能[在浏览器里运行](https://zoetrope.furkankly.dev/zh-cn/app/)，
通过 [ratzilla](https://github.com/ratatui/ratzilla) 编译成 WebAssembly。可以从磁盘打开会话，
或者把一份会话记录拖到页面上。在那里同样一切都留在本地。

## 功能

**图**
- 每个 agent 一个节点：主会话、它的子 agent，以及工作流分组，其中的子节点嵌套在下面
- 每张卡片都显示状态、当前工具、工具数量和输出 token
- agent 工作时连线会动起来，结束后静止下来
- 工具调用以小标签的形式显示在对应 agent 下方（`⚒ bash ×5`，或单次调用时实时计时的
  `⚒ bash 0.5s`），最后变成 `✓` 或 `✗`
- 图超出屏幕后，小地图会显示你的视口所在的位置

**时间回溯**
- 实时会话和回放会话共用一条可拖动的时间线
- 按事件而不是按挂钟时间索引，所以忙碌的一分钟会得到足够的空间，而不是被压成一条细线
- 拖动、暂停、在提示词阶段之间跳转，或者跳回实时的末端
- 往回拖时，你看到的就是会话在那一刻的样子：agent 回到未完成状态，工具数量减少，图也缩回去
- 可选的空闲压缩：跳过空档，或者保持真实的时间节奏

**查看细节**
- 点击任意 agent 查看它的来历：启动它的提示词、前后的推理、它的模型，以及它做过的每次工具调用和耗时
- 会话信息浮层：agent 为会话记下的信息（Claude Code：模式、权限、排队的操作、文件编辑、最近的提示词；Codex：应用、版本、工作目录；pi 和 omp：工作目录、思考级别、压缩次数、出错和中止的轮次）
- `zoe inspect` 无界面地打印整棵树，所以不需要 TTY 也能在任何地方运行

**读取你的会话**
- 实时跟随正在运行的会话，或者回放已经结束的会话
- 读取会话写下的一切：主记录、它的子 agent，以及带有自己子节点的工作流，所以图是完整的
- agent 写入它没见过的内容时也能继续：不认识的记录会被跳过，不会导致崩溃
- 只读，而且完全不联网（见下文）

## 按键

`space` 播放/暂停 · `[` `]` 上一个/下一个提示词 · `End` 或 `g` 跳到实时 · 拖动进度条定位 ·
`?` 查看其余所有按键。

<details>
<summary>完整按键表</summary>

| 按键 | 操作 |
| --- | --- |
| `space` | 播放 / 暂停（从播放头处继续） |
| `[` / `]` | 上一个 / 下一个提示词阶段 |
| `End` / `g` | 跳到实时末端 |
| `s` | 切换空闲压缩（真实节奏，或跳过空闲段） |
| 鼠标拖动 | 沿进度条定位 |
| `o` / `f` | 镜头：总览 / 跟随 |
| `r` | 重新布局（整理图） |
| 方向键 / `Tab` / `Shift-Tab` | 在 agent 之间移动 |
| `h` `j` `k` `l` | 平移图 |
| `+` / `-` / `0` | 放大 / 缩小 / 复位 |
| `c` | 以选中的 agent 为中心 |
| 点击 | 打开 agent 的详情面板 |
| `j` / `k` / `PgUp` / `PgDn` | 滚动详情面板 |
| `<` / `>` | 加宽 / 收窄详情面板；收到最窄后再按会隐藏它，agent 仍保持选中 |
| 拖动面板边缘 | 调整详情面板宽度 |
| `i` | 会话信息浮层 |
| `?` | 帮助浮层 |
| `L` | 下一种语言（English、简体中文） |
| `t` | 下一个主题（dark、light、terminal） |
| `esc` | 关闭浮层 / 取消选择 |
| `q` / `ctrl-c` | 退出 |

选中 agent 时 `j` / `k` 滚动详情面板，否则用来平移图。
面板打开时占窗口的 70%，最多 100 列。

</details>

按 `f` 把镜头交给正在发生的事，它会滑向刚刚有动作的 agent。
观看一次实时运行就是这个样子：

![跟随模式下的 zoetrope，镜头追踪正在工作的 agent](https://raw.githubusercontent.com/furkankly/zoetrope/main/assets/zoetrope-follow.gif)

也可以自己操作：平移、在指针处缩放、打开 agent 的面板，或者拖动进度条回到会话的过去。

![平移、缩放、打开详情面板以及拖动进度条](https://raw.githubusercontent.com/furkankly/zoetrope/main/assets/zoetrope-tour.gif)

## 内部原理

zoetrope 把会话记录当作**只追加的事件日志**。它跟踪这些文件，谨慎地解析每一行，
再把它们折叠成一个由 agent、工具调用和提示词组成的派生模型。没有任何东西被原地修改。
模型是目前为止所见事实的纯函数，所以往回定位是精确的。

把日志变成一个可以观看的会话，靠的是下面几点：

- **两个时钟，互不干扰。** 播放头走的是内容时间，也就是会话自己的时间戳，
  模型认定为真的一切都取决于播放头的位置。展示时间是你已经看了多久，只有动画会读取它。
  速度、空闲压缩和拖动只改变播放头怎么走，从不改变会话记录下发生了什么。
- **实时和回放共用一条时间线。** 在实时末端之前，它按节奏向前走；到了末端，
  它停在那里，新追加的内容一到就折叠进来。实时会话和保存下来的记录只在播放头的起点上不同。
  同一个引擎，同样的操作。
- **以事实为准，而不是猜测。** 父子关系、完成状态和命名都来自格式中实际记录的内容
  （子 agent 的 `toolUseId`、工作流的 `runId`、journal 的 `result`），而不是猜测字符串或时间。
- **镜头归你，历史不归你。** 记录是不可变的，图也从不会在你眼前自己重新排列（按 `r` 重新布局）。
  镜头会跟随正在发生的事，直到你动了它，之后就停在你放下的位置。
- **零网络，可以验证。** 整个依赖树中没有任何 HTTP 客户端，
  `tokio` 也没有启用它的 `net` 功能。`cargo tree` 就是证明。这是一个你可以检查的性质，而不是一句承诺。

模型、时间线和渲染都在**可移植核心**里，这是一个没有 IO、可以编译到任何目标
（包括 WebAssembly）的库。原生前端（本 crate 中的 `zoe` 二进制文件）和浏览器前端
（`web/wasm/` 下的 `zoetrope-web` crate，运行托管的应用）都建立在它之上，
区别只在于各自的 IO 和事件循环。

模块划分和会话记录格式见 [`docs/DESIGN.md`](https://github.com/furkankly/zoetrope/blob/main/docs/DESIGN.md)，
上面这些不变量的完整说明见 [`docs/ARCHITECTURE.md`](https://github.com/furkankly/zoetrope/blob/main/docs/ARCHITECTURE.md)。

## 关于会话记录格式

zoetrope 读取的会话记录格式没有公开文档，属于写入它们的 agent 的内部实现，
随时可能变化。zoetrope 的设计是降级而不是崩溃：不认识的记录会被跳过，缺失的字段有回退值，
格式错误的行也不会拖垮整个会话。如果其中任何一个的新版本让某些内容显示异常，
请[提交 issue](https://github.com/furkankly/zoetrope/issues)。

## 参与贡献

欢迎提交 pull request。支持另一个 agent 只需要在 `src/provider/` 下新增一个 provider 目录；
[`docs/DISCOVERY.md`](https://github.com/furkankly/zoetrope/blob/main/docs/DISCOVERY.md)
说明了一个 provider 由什么组成，以及用什么来证明它是对的。

- 本项目所有提交信息都遵循 [Conventional Commits](https://www.conventionalcommits.org/)（例如 `feat(timeline): index the playhead by event instead of wall-clock`、`fix(tailer): fold appends at the live edge without rebuilding`）。更新日志由 [git-cliff](https://github.com/orhun/git-cliff) 从提交信息生成，不符合规范的提交会被丢弃。
- 提交 PR 前请运行 `cargo fmt`、`cargo clippy` 和 `cargo test`。
- 这些命令覆盖可移植核心和原生前端。浏览器前端是第二个 crate
  （`web/wasm/` 中的 `zoetrope-web`），只能为 wasm32 构建，所以它不在根 workspace 中，
  根目录下的 `cargo` 命令都不会碰到它。在仓库根目录用 `bash web/scripts/build-wasm.sh` 构建它，
  用 `cd web/wasm && cargo clippy` 检查它（它的 `.cargo/config.toml` 把默认目标设为 wasm32）。

## 许可证

[MIT](https://github.com/furkankly/zoetrope/blob/main/LICENSE)。

## 致谢

- [ratatui](https://github.com/ratatui/ratatui)，终端 UI 框架
- [rataflow](https://github.com/furkankly/rataflow)，节点图组件
- [ratzilla](https://github.com/ratatui/ratzilla)，WebAssembly 后端
