---
title: 安装
description: 用 Homebrew、cargo 或预编译二进制文件安装 zoetrope 这个 Claude Code、Codex 和 pi 会话可视化工具（也可以从源码构建），或者跳过安装，直接在浏览器里运行。
---

<!-- translated from guides/install.md sha256:56d59a8ef2ab -->

zoetrope 有两种运行方式：安装一个终端应用，或者使用编译成 WebAssembly、在浏览器中运行的同一个可移植核心。
浏览器应用完全不需要安装。

## 在浏览器里运行

试用 zoetrope 最快的方式是浏览器应用：打开时它会加载一个演示会话，
之后你可以浏览自己的会话，或者拖入一份会话记录。

- **[打开浏览器应用 →](/zh-cn/app/)**

它完全在你的电脑上运行（它是以静态页面形式提供的 WebAssembly），你的会话记录从不会被上传。
操作方式见[用法与按键](/zh-cn/guides/usage/)，和原生应用完全相同。

## 安装终端应用

无论用哪种方式安装，项目名都是 `zoetrope`，它提供的命令是 `zoe`。

### Homebrew

在 macOS 和 Linux 上：

```sh
brew install furkankly/tap/zoetrope
```

这个 formula 为 Apple Silicon、Intel macOS 以及 arm64 或 x86_64 Linux 提供预编译二进制文件，
不需要 Rust 工具链。`brew upgrade zoetrope` 会跟进新版本。

### Cargo

如果你已经有 Rust 工具链，crates.io 上发布了一个 crate：

```sh
cargo install zoetrope
```

### 预编译二进制文件

每个[版本](https://github.com/furkankly/zoetrope/releases)都附带从打标签的那个提交构建出的压缩包：

| 平台 | 压缩包 |
| --- | --- |
| macOS，Apple Silicon | `zoetrope-<version>-aarch64-apple-darwin.tar.gz` |
| macOS，Intel | `zoetrope-<version>-x86_64-apple-darwin.tar.gz` |
| Linux，arm64（`musl`） | `zoetrope-<version>-aarch64-unknown-linux-musl.tar.gz` |
| Linux，x86_64（`musl`） | `zoetrope-<version>-x86_64-unknown-linux-musl.tar.gz` |
| Windows，x86_64 | `zoetrope-<version>-x86_64-pc-windows-msvc.zip` |

解压一个，把 `zoe` 放到 `PATH` 中的某个位置即可。Linux 版本是静态链接的（`musl`），
所以不挑发行版。Windows 只提供二进制文件，不在 Homebrew tap 中。

### 从源码构建

```sh
git clone https://github.com/furkankly/zoetrope zoetrope
cd zoetrope
cargo build --release
# binary at ./target/release/zoe
```

### 要求

- Homebrew 和预编译二进制文件这两种方式完全不需要工具链。
- 构建（`cargo install` 或从源码构建）需要较新的稳定版 Rust 工具链（推荐使用 `rustup`）。
- 一个支持真彩色和鼠标事件的终端（大多数现代终端都支持）。

## 在 Herdr 中

如果你在 [Herdr](https://herdr.dev) 中运行 agent，`herdr-plugin/` 中的插件是第三种方式，
而且在没有安装 zoetrope 时会帮你安装：

```bash
herdr plugin install furkankly/zoetrope/herdr-plugin
```

按一个键，它就会把当前聚焦窗格的会话打开成图。见[用法](/zh-cn/guides/usage/#启动herdr-中)。

## 自己构建浏览器应用

浏览器前端不在发布的 crate 中：它是一个单独的、不发布的 crate `zoetrope-web`，只能为 wasm32 构建，
所以它不在根 workspace 中，根目录下的 `cargo` 命令都不会碰到它。它和这个网站一起放在
[`web/`](https://github.com/furkankly/zoetrope/tree/main/web) 下（crate 本身在 `web/wasm/`），
由 [`trunk`](https://trunkrs.dev) 编译成 wasm，并通过 Astro 提供：

```sh
cd web
pnpm install
pnpm build          # builds the wasm, then the static site → web/dist/
pnpm dev            # or: run the dev server at http://localhost:4321
```

你需要 `wasm32-unknown-unknown` 目标（`rustup target add wasm32-unknown-unknown`）
和 `trunk`（`cargo install trunk`）。`pnpm build:wasm`（也就是 `bash scripts/build-wasm.sh`）
只构建 wasm；在仓库根目录用 `cd web/wasm && cargo clippy` 检查它，
那个 crate 的 `.cargo/config.toml` 把默认目标设为 wasm32，所以不需要额外参数。

## 状态

处于早期阶段，尚未正式发布。用来查看你自己的会话已经可以了，但按键、CLI 以及它读取的磁盘格式仍可能变化。
如果有什么看起来不对，请[提交 issue](https://github.com/furkankly/zoetrope/issues)。
