<div align="center">
    <img src="crates/kreq-app/assets/images/logo_250.png" alt="KReq Logo" width="96" />
    <h1>KReq: Modern Pure-Rust API Client</h1>
    <p>A fast, lightweight desktop API client with unified HTTP / WebSocket / MCP tabs, live AI streaming (SSE & NDJSON), auto-parsed cURL, encrypted secret vault, collections, and multi-format importing built in Pure Rust with GPUI.</p>
    <img src="https://img.shields.io/github/last-commit/klpod221/kreq?style=for-the-badge&color=84cc16&labelColor=111827" alt="Last Commit">
    <img src="https://img.shields.io/github/stars/klpod221/kreq?style=for-the-badge&color=facc15&labelColor=111827" alt="GitHub Stars">
    <img src="https://img.shields.io/github/repo-size/klpod221/kreq?style=for-the-badge&color=a78bfa&labelColor=111827" alt="Repo Size">
    <img src="https://img.shields.io/badge/License-GPL--3.0--or--later-blue.svg?style=for-the-badge&color=34d399&labelColor=111827" alt="License">
    <img src="https://img.shields.io/badge/GPUI-0.3-38bdf8?style=for-the-badge&labelColor=111827" alt="GPUI 0.3">
    <br/>
    <a href="https://github.com/sponsors/klpod221">
        <img src="https://img.shields.io/badge/Sponsor-GitHub-ea4aaa?style=for-the-badge&logo=github&labelColor=111827" alt="GitHub Sponsors">
    </a>
    <a href="https://www.buymeacoffee.com/klpod221">
        <img src="https://img.shields.io/badge/Buy%20Me%20a%20Coffee-ffdd00?style=for-the-badge&logo=buy-me-a-coffee&logoColor=black&labelColor=111827" alt="Buy Me a Coffee">
    </a>
</div>

## 📝 Description

**KReq** is a modern, GPU-accelerated API client crafted in **Pure Rust** with **GPUI** and the shared **[klpod221-kit](https://github.com/klpod221/klpod221-kit)** ecosystem foundation. Built alongside [Kerminal](https://github.com/klpod221/kerminal), it delivers a calm native aesthetic, instant startup, low memory footprint, and encrypted local-first SQLite persistence—without Electron bloat.

Perfect for backend engineers, AI developers, and anyone who wants one crisp, keyboard-friendly desktop tool for **REST/GraphQL**, **AI streaming (OpenAI / Anthropic / Gemini / Ollama)**, **WebSocket**, and **MCP servers**.

## 🚀 Table Of Content

- [📝 Description](#-description)
- [🚀 Table Of Content](#-table-of-content)
- [✨ Features](#-features)
  - [🚀 Unified HTTP / WebSocket / MCP Workbench](#-unified-http--websocket--mcp-workbench)
  - [🤖 Live AI Streaming (SSE \& NDJSON)](#-live-ai-streaming-sse--ndjson)
  - [📥 Multi-Format API Importer \& Code Generation](#-multi-format-api-importer--code-generation)
  - [🗂️ Collections, Environments \& Encrypted Vault](#️-collections-environments--encrypted-vault)
  - [🎨 User Interface \& Ecosystem](#-user-interface--ecosystem)
- [⌨️ Keyboard Shortcuts](#️-keyboard-shortcuts)
- [📦 Installation](#-installation)
- [🚀 Development](#-development)
- [🤝 Contributing](#-contributing)
- [❗ Known Issues](#-known-issues)
- [📝 License](#-license)
- [👤 Author](#-author)
- [🙏 Acknowledgments](#-acknowledgments)
- [📮 Support](#-support)
- [⭐ Star History](#-star-history)

## ✨ Features

### 🚀 Unified HTTP / WebSocket / MCP Workbench
- **First-class `HTTP` / `WS` / `MCP` tabs**: save WebSocket and MCP requests right inside Collections & History, sharing `{{var}}` Environments and Collection Auth (`Inherit`) & Headers
- **`Collection / [folder /] Request Name` breadcrumb bar**: rename requests inline (`Enter` to save), open Collection Settings in one click, and toggle **Auto Save** (800ms debounced silent save)
- **Auto-parse cURL in URL bar**: paste any single-line or multi-line `curl` command directly into the address bar to auto-fill Method, URL, Params, Headers, Auth, and Body
- Toggleable horizontal and vertical split layout with a resizable sidebar and dirty-tab close confirmation
- **2-way URL ↔ Params sync**: editing query parameters updates the URL bar and vice versa
- Full authentication support: **Inherit from Collection**, **None**, **Bearer Token**, **Basic Auth**, and **API Key** (Header or Query Param)
- Flexible request bodies: **None**, **JSON** (with **Format JSON**), **Raw**, **Form URL-Encoded**, **Multipart Form-Data** (text & files), **Binary File**, and **GraphQL** (query + variables)
- Session **Cookie Jar** & Response Cookies tab, global + per-request **Proxy**, **Response Search (`Ctrl+F`)**, and native file dialogs (**Save Response**, **Open File**, **Export to File**)
- **MCP Server Workbench**: discover and test **Streamable HTTP** and **Stdio** MCP servers (`Tools` / `Resources` / `Prompts`), auto-generate JSON arguments from `inputSchema`, and toggle **`Formatted` / `Raw`** output (automatically unwrapping embedded JSON in `content[].text`)
- Async execution on Tokio with immediate **`CancellationToken`** cancellation

### 🤖 Live AI Streaming (SSE & NDJSON)
- Sending any HTTP request that responds with `text/event-stream` or `application/(x-)ndjson` automatically switches the Response Panel to the live **`Stream`** tab with a **`Stop`** button
- Built-in **AI Stream Preview** assembles streamed token deltas in real time with one-click Copy:
  - **OpenAI** Chat Completions & Responses API
  - **Anthropic** Messages
  - **Gemini** (`alt=sse`)
  - **Ollama** NDJSON (`/api/chat` & `/api/generate`)

### 📥 Multi-Format API Importer & Code Generation
- Auto-detecting **Import API / Document** modal supporting:
  - **`cURL`** commands (multiline `\`, headers, auth, JSON/raw body, query params)
  - **`OpenAPI 3.x`** (JSON & YAML) with `$ref` schema synthesis and auto-created `base_url` environment
  - **`Swagger 2.0`** (JSON & YAML)
  - **`Postman Collection v2.1`** (recursive folder flattening, auth, params, headers, body)
  - **`Insomnia v4`** export JSON
  - **`KReq`** native export JSON
  - Direct **Import from URL** or **Open File**
- **Code Snippet Generator** (`</>`) exporting any request to **`cURL`**, **`Fetch (JS)`**, **`Rust (reqwest)`**, and **`Python (requests)`**

### 🗂️ Collections, Environments & Encrypted Vault
- Local-first **SQLite** storage (`dirs::data_dir()/kreq/kreq.db`) with automatic migrations
- Collapsible **Collections** sidebar with **nested folder grouping** (`Set Folder...`), Collection-level default Auth (`Inherit`) & Headers, search filtering, and right-click context menus
- **JSONPath variable extraction** (`Extract` tab) for response chaining between requests
- **Environments** manager and TopBar quick-switcher with `{{var_name}}` interpolation and dynamic variables (`{{$uuid}}`, `{{$timestamp}}`, `{{$randomInt}}`)
- **Encrypted Secret Vault (`klpod221-vault`)**: Environment variables are transparently encrypted at rest in SQLite with **AES-256-GCM**, storing the master key in the **OS Keychain** (with automatic mode-`0600` local keyfile fallback)
- Automatic request **History** (up to 200 recent entries) with method/status badges and one-click restore

### 🎨 User Interface & Ecosystem
- Powered by **[klpod221-kit](https://github.com/klpod221/klpod221-kit)** (`klpod221-core`, `klpod221-vault`, `klpod221-ui`, `klpod221-gpui`)
- Default **Lime** accent (`#84cc16` dark / `#65a30d` light) with **Light / Dark** toggle and accent color picker in **Settings → Appearance**
- Built-in **Auto-Updater** checking GitHub Releases (TopBar badge + **Settings → About**)
- **Command Palette** (`Ctrl+K`) for instant actions, new `HTTP`/`WS`/`MCP` tabs, and fuzzy jumping to saved requests

## ⌨️ Keyboard Shortcuts

| Shortcut | Action |
| --- | --- |
| `Ctrl+Enter` | Send active request |
| `Ctrl+S` | Save active request |
| `Ctrl+T` | New request tab |
| `Ctrl+W` | Close active tab |
| `Ctrl+F` | Search response body |
| `Ctrl+K` | Open Command Palette |
| `Ctrl+B` | Toggle sidebar |
| `Esc` | Close active modal |

## 📦 Installation

### Arch Linux (AUR)
```bash
yay -S kreq-bin   # prebuilt binary (recommended)
yay -S kreq       # build from source
```

### Other Platforms
Download the latest release for **Linux** (`.AppImage`, `.deb`, `.rpm`, `.tar.gz`, Flatpak), **macOS** (`.dmg`), and **Windows** (`.exe`, `.msi`, `.zip`) from [GitHub Releases](https://github.com/klpod221/kreq/releases).

## 🚀 Development

### Prerequisites
- **Rust** (latest stable, with `cargo`)
- **System libraries** (Linux): Wayland/X11, Vulkan/OpenGL, `fontconfig`, and `libxkbcommon` development headers

### Build & Run

```bash
git clone https://github.com/klpod221/kreq.git
cd kreq

# Run in development mode
cargo run -p kreq-app

# Run architecture check, check, tests, and clippy
cargo xtask ci
cargo clippy --workspace --all-targets

# Build release binary
cargo build --release
```

### Project Structure

- **`crates/kreq-core`**: Pure Rust domain logic (HTTP & streaming engine, WebSocket client, MCP client, JSONPath extractor, `{{var}}` resolver, multi-format importers, codegen, `SecretVault`, and SQLite storage) with zero UI dependencies.
- **`crates/kreq-app`**: Desktop binary (`kreq`) built with GPUI 0.3, `klpod221-ui`, and `klpod221-gpui`.
- **`xtask`**: Developer tooling (`cargo xtask ci` enforces architecture boundaries, checks, and tests).

### Key Technologies

| Layer | Technology | Purpose |
| --- | --- | --- |
| UI Framework | GPUI 0.3 | GPU-accelerated native desktop UI |
| Ecosystem Kit | `klpod221-kit` | `klpod221-core`, `klpod221-vault`, `klpod221-ui`, `klpod221-gpui` |
| Core & Async | Rust + Tokio | Concurrency, live streaming, and request cancellation |
| HTTP & WS | `reqwest` + `tokio-tungstenite` | HTTP/SSE/NDJSON streaming, cookies, proxy, and WebSocket |
| Storage | SQLite (`sqlx`) | Local-first persistence with encrypted Environment Vault |
| Native Dialogs | `rfd` | Cross-platform Open / Save file pickers |
| Spec Parsing | `serde_json` + `serde_yaml_ng` | OpenAPI 3.x, Swagger 2.0, Postman, Insomnia, and native JSON |

## 🤝 Contributing

Contributions are welcome! Please follow these guidelines:

1. Fork the repository
2. Create a feature branch (`git checkout -b feature/amazing-feature`)
3. Commit your changes (`git commit -m 'Add amazing feature'`)
4. Push to the branch (`git push origin feature/amazing-feature`)
5. Open a Pull Request

## ❗ Known Issues

- **macOS signing & notarization**: macOS builds are **not signed/notarized yet** due to Apple Developer Program fees (**99 USD/year**). You can build from source or clear the quarantine flag after installing: `xattr -rd com.apple.quarantine /Applications/KReq.app`.

## 📝 License

This project is licensed under the [GPL-3.0 License](https://www.gnu.org/licenses/gpl-3.0.html) - see the [LICENSE](LICENSE) file for details.

## 👤 Author

**Bùi Thanh Xuân (klpod221)**

- Website: [klpod221.com](https://klpod221.com)
- GitHub: [@klpod221](https://github.com/klpod221)
- Email: [klpod221@gmail.com](mailto:klpod221@gmail.com)

## 🙏 Acknowledgments

- **GPUI** - For the GPU-accelerated Rust UI framework
- **klpod221-kit** - For the shared design tokens, core utils, vault, and GPUI components
- **reqwest** & **tokio-tungstenite** - For async HTTP streaming and WebSocket support
- **SQLx** - For async SQLite persistence
- **Lucide** - For the crisp icon set

## 📮 Support

If you encounter any issues or have questions:

1. Check existing [Issues](https://github.com/klpod221/kreq/issues)
2. Create a new issue with detailed information
3. Contact via email: klpod221@gmail.com

## ⭐ Star History

<a href="https://www.star-history.com/?repos=klpod221%2Fkreq&type=date&legend=bottom-right">
 <picture>
   <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/chart?repos=klpod221/kreq&type=date&theme=dark&legend=top-left" />
   <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/chart?repos=klpod221/kreq&type=date&legend=top-left" />
   <img alt="Star History Chart" src="https://api.star-history.com/chart?repos=klpod221/kreq&type=date&legend=top-left" />
 </picture>
</a>

---

<div align="center">
    <p>Made with ❤️ by klpod221</p>
    <p>⭐ Star this repository if you find it helpful!</p>
</div>
