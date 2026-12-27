<div align="center">
    <img src="crates/kreq-app/assets/images/logo_250.png" alt="KReq Logo" width="96" />
    <h1>KReq: Modern Pure-Rust API Client</h1>
    <p>A fast, lightweight desktop API client with multi-tab HTTP workbench, environments, collections, code generation, and multi-format OpenAPI/Swagger/Postman/Insomnia/cURL importing built in Pure Rust with GPUI.</p>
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

**KReq** is a modern, GPU-accelerated API client crafted in **Pure Rust** with **GPUI** and the shared **[klpod221-ui](https://github.com/klpod221/klpod221-ui)** design system. Designed as part of the same desktop ecosystem as [Kerminal](https://github.com/klpod221/kerminal), it brings a calm native aesthetic, instant startup, low memory footprint, and local-first SQLite persistence—without Electron bloat.

Perfect for backend engineers, full-stack developers, and anyone who wants a crisp, keyboard-friendly REST client that imports straight from cURL, OpenAPI/Swagger, Postman, or Insomnia.

## 🚀 Table Of Content

- [📝 Description](#-description)
- [🚀 Table Of Content](#-table-of-content)
- [✨ Features](#-features)
  - [🚀 Request \& Response Workbench](#-request--response-workbench)
  - [📥 Multi-Format API Importer \& Code Generation](#-multi-format-api-importer--code-generation)
  - [🗂️ Collections, Environments \& History](#️-collections-environments--history)
  - [🎨 User Interface \& Ecosystem](#-user-interface--ecosystem)
- [⌨️ Keyboard Shortcuts](#️-keyboard-shortcuts)
- [🚀 Development](#-development)
  - [Prerequisites](#prerequisites)
  - [Installation](#installation)
  - [Project Structure](#project-structure)
  - [Key Technologies](#key-technologies)
- [🤝 Contributing](#-contributing)
- [📝 License](#-license)
- [👤 Author](#-author)
- [🙏 Acknowledgments](#-acknowledgments)
- [📮 Support](#-support)
- [⭐ Star History](#-star-history)

## ✨ Features

### 🚀 Request & Response Workbench
- Multi-tab HTTP workbench (`GET`, `POST`, `PUT`, `PATCH`, `DELETE`, `HEAD`, `OPTIONS`) with dirty-state indicators
- Toggleable horizontal and vertical split layout with a resizable sidebar
- **2-way URL ↔ Params sync**: editing query parameters updates the URL bar and vice versa
- Full authentication support: **None**, **Bearer Token**, **Basic Auth**, and **API Key** (Header or Query Param)
- Flexible request bodies: **None**, **JSON** (with one-click **Format JSON**), **Raw** (custom `Content-Type`), and **Form URL-Encoded**
- Async execution on Tokio with **`CancellationToken`** support so in-flight requests can be cancelled immediately
- Rich response viewer with status, timing (`ms`), and size badges, **`Pretty` / `Raw`** toggle, clipboard copy, syntax-highlighted read-only `CodeEditor` (auto-detected from `Content-Type`), and response headers table

### 📥 Multi-Format API Importer & Code Generation
- Auto-detecting **Import API / Document** modal supporting:
  - **`cURL`** commands (multiline `\`, headers, auth, JSON/raw body, query params)
  - **`OpenAPI 3.x`** (JSON & YAML) with `$ref` schema synthesis and auto-created `base_url` environment
  - **`Swagger 2.0`** (JSON & YAML)
  - **`Postman Collection v2.1`** (recursive folder flattening, auth, params, headers, body)
  - **`Insomnia v4`** export JSON
  - **`KReq`** native export JSON
  - Direct **Import from URL** (e.g. `http://localhost:8000/openapi.json`)
- **Code Snippet Generator** (`</>`) exporting any request to **`cURL`**, **`Fetch (JS)`**, **`Rust (reqwest)`**, and **`Python (requests)`**

### 🗂️ Collections, Environments & History
- Local-first **SQLite** storage (`dirs::data_dir()/kreq/kreq.db`) with automatic migrations
- Collapsible **Collections** sidebar with search filtering, inline collection creation, and right-click context menus (`New Request`, `Duplicate`, `Copy as cURL`, `Copy Export JSON`, `Delete`)
- Automatic request **History** (up to 200 recent entries) with method/status badges and one-click restore
- **Environments** manager and TopBar quick-switcher with `{{var_name}}` interpolation and dynamic variables (`{{$uuid}}`, `{{$timestamp}}`, `{{$randomInt}}`)

### 🎨 User Interface & Ecosystem
- Powered by **[klpod221-ui](https://github.com/klpod221/klpod221-ui)** for consistent typography, `ControlSize` scale, and components across klpod221's apps
- Default **Lime** accent (`#84cc16` dark / `#65a30d` light) derived from the KReq logo, with **Light / Dark** toggle and accent color picker in **Settings → Appearance**
- Unified **Settings** modal (Appearance, HTTP Defaults, Shortcuts, About) matching Kerminal's layout
- **Command Palette** (`Ctrl+K`) for instant actions and fuzzy jumping to saved requests

## ⌨️ Keyboard Shortcuts

| Shortcut | Action |
| --- | --- |
| `Ctrl+Enter` | Send active request |
| `Ctrl+S` | Save active request |
| `Ctrl+T` | New request tab |
| `Ctrl+W` | Close active tab |
| `Ctrl+K` | Open Command Palette |
| `Ctrl+B` | Toggle sidebar |
| `Esc` | Close active modal |

## 🚀 Development

### Prerequisites
- **Rust** (latest stable, with `cargo`)
- **System libraries** (Linux): Wayland/X11, Vulkan/OpenGL, `fontconfig`, and `libxkbcommon` development headers

### Installation

1. Clone the repository
```bash
git clone https://github.com/klpod221/kreq.git
cd kreq
```

2. Run in development mode
```bash
cargo run -p kreq-app
```

3. Run architecture check and tests
```bash
cargo run -p xtask -- check-arch
cargo test -p kreq-core
cargo clippy --workspace --all-targets
```

4. Build for production
```bash
cargo build --release
```

The compiled binary will be available at `target/release/kreq`.

### Project Structure

KReq is organized as a Pure Rust Cargo Workspace mirroring [Kerminal](https://github.com/klpod221/kerminal):

- **`crates/kreq-core`**: Pure Rust domain logic (HTTP executor via `reqwest`, `{{var}}` resolver, 2-way query sync, multi-format importers, code generator, and SQLite storage via `sqlx`) with zero UI dependencies.
- **`crates/kreq-app`**: Main desktop binary (`kreq`) built with GPUI 0.3 and `klpod221-ui`, composing `AppShell`, `TopBar`, resizable `SidebarView`, Request/Response workbench, and modals.
- **`xtask`**: Developer tooling (`cargo run -p xtask -- check-arch` enforces that `kreq-core` never depends on GPUI or UI crates).

### Key Technologies

| Layer | Technology | Purpose |
| --- | --- | --- |
| UI Framework | GPUI 0.3 | GPU-accelerated native desktop UI |
| Design System | `klpod221-ui` | Shared components, `CodeEditor`, `KeyValueTable`, `Tabs`, and `Theme` |
| Core & Async | Rust + Tokio | Native performance, concurrency, and request cancellation |
| HTTP Client | `reqwest` + `rustls-tls` | HTTP execution, compression, cookies, and TLS |
| Storage | SQLite (`sqlx`) | Local-first persistence for collections, environments, history, and settings |
| Spec Parsing | `serde_json` + `serde_yaml_ng` | OpenAPI 3.x, Swagger 2.0, Postman, Insomnia, and native JSON |

## 🤝 Contributing

Contributions are welcome! Please follow these guidelines:

1. Fork the repository
2. Create a feature branch (`git checkout -b feature/amazing-feature`)
3. Commit your changes (`git commit -m 'Add amazing feature'`)
4. Push to the branch (`git push origin feature/amazing-feature`)
5. Open a Pull Request

## 📝 License

This project is licensed under the [GPL-3.0 License](https://www.gnu.org/licenses/gpl-3.0.html) - see the [LICENSE](LICENSE) file for details.

## 👤 Author

**Bùi Thanh Xuân (klpod221)**

- Website: [klpod221.com](https://klpod221.com)
- GitHub: [@klpod221](https://github.com/klpod221)
- Email: [klpod221@gmail.com](mailto:klpod221@gmail.com)

## 🙏 Acknowledgments

- **GPUI** - For the GPU-accelerated Rust UI framework
- **klpod221-ui** - For the shared GPUI component library & theme engine
- **reqwest** - For the ergonomic async HTTP client in Rust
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
