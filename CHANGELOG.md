# Changelog

All notable changes to **KReq** will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.2.1] - 2026-12-28

### Added
- **`Collection / Request Name` Breadcrumb Bar**: Added an editable breadcrumb bar above the URL bar with inline request renaming (`Enter` to save) and clickable Collection Settings link.
- **MCP `Formatted` / `Raw` Toggle & Auto-Schema Args**: MCP tool outputs now unwrap and pretty-print embedded JSON inside `content[].text` by default (with a `Raw` toggle), and selecting a tool auto-generates a JSON arguments skeleton from `inputSchema`.
- **Auto Save**: Added a persisted **Auto Save** toggle (breadcrumb bar + **Settings → HTTP Defaults**) with 800ms debounced silent saving for saved requests.

### Fixed
- Fixed missing flex-column layout on MCP `CodeEditor` wrappers so JSON arguments and tool outputs render at full height.

## [0.2.0] - 2026-12-28

### Added
- **Encrypted Environment Vault (`klpod221-vault`)**: Environment variables (API keys, tokens, secrets) are transparently encrypted at rest in SQLite using **AES-256-GCM** (`kreq-vault:v1:`), storing the master key in the **OS Keychain** with automatic fallback to a mode-`0600` local keyfile, plus a live Vault status badge in the Environments modal.
- **Unified `HTTP` / `WebSocket` / `MCP` Workspace Tabs**: Create and save WebSocket and MCP (Streamable HTTP & Stdio) requests directly in Collections & History, sharing `{{var}}` Environments and Collection Auth (`Inherit`) & Headers.
- **Automatic HTTP Streaming (`SSE` / `NDJSON` / AI Stream)**: Sending a request that returns `text/event-stream` or `application/(x-)ndjson` automatically switches the Response Panel to the live **Stream** tab with a **Stop** button and **AI Stream Preview** (OpenAI, Anthropic, Gemini, Ollama).
- **Auto-Parse cURL in URL Bar**: Paste any single-line or multi-line `curl` command directly into the URL bar to auto-fill Method, URL, Params, Headers, Auth, and Body.
- **Expanded Request Bodies & Codegen**: Added `Multipart Form-Data`, `Binary File`, and `GraphQL` (query + variables) request bodies with matching code generation.
- **Session Cookies, Proxy & Auto-Updater**: Added persistent Cookie Jar & Response Cookies tab, global + per-request HTTP proxy settings, and update check badge in TopBar & About modal.
- **Response Chaining & Collection Organization**: Added JSONPath variable extraction (`Extract` tab), nested folder grouping (`Set Folder...`), and Collection-level default Auth (`Inherit`) & Headers.
- **Workbench Polish**: Native file dialogs (Save Response, Open File import, Export to File), Response Search (`Ctrl+F`), and dirty-tab close confirmation.

## [0.1.0-beta.1] - 2026-12-28

Initial public beta release of **KReq**, a pure-Rust GPU-accelerated desktop API client built with **GPUI 0.3** and the shared **klpod221-ui** design system.

### Added

#### Request & Response Workbench
- Multi-tab HTTP workbench supporting `GET`, `POST`, `PUT`, `PATCH`, `DELETE`, `HEAD`, and `OPTIONS` with dirty-state indicators.
- Toggleable horizontal and vertical split layouts with a resizable sidebar.
- Two-way `URL <-> Params` synchronization.
- Authentication presets: `None`, `Bearer Token`, `Basic Auth`, and `API Key` (Header or Query Param).
- Request bodies: `None`, `JSON` (with one-click Format JSON), `Raw` (custom `Content-Type`), and `Form URL-Encoded`.
- Non-blocking async execution on Tokio with immediate request cancellation via `CancellationToken`.
- Response viewer featuring status, timing (`ms`), and size badges, `Pretty` / `Raw` toggle, clipboard copy, syntax-highlighted read-only `CodeEditor`, and response headers table.

#### Multi-Format API Importer & Code Generation
- Auto-detecting **Import API / Document** modal supporting:
  - `cURL` commands (multiline `\`, headers, auth, JSON/raw body, query params)
  - `OpenAPI 3.x` (JSON & YAML) with `$ref` synthesis and automatic `base_url` environment creation
  - `Swagger 2.0` (JSON & YAML)
  - `Postman Collection v2.1` (recursive folder flattening, auth, params, headers, body)
  - `Insomnia v4` export JSON
  - `KReq` native export JSON
  - Direct **Import from URL**
- Code Snippet Generator (`</>`) exporting requests to `cURL`, `Fetch (JS)`, `Rust (reqwest)`, and `Python (requests)`.

#### Collections, Environments & History
- Local-first SQLite persistence (`dirs::data_dir()/kreq/kreq.db`) with automatic migrations.
- Collapsible Collections sidebar with search filtering, inline collection creation, and right-click context menus (`New Request`, `Duplicate`, `Copy as cURL`, `Copy Export JSON`, `Delete`).
- Automatic request History (up to 200 recent entries) with method/status badges and one-click restore.
- Environments manager and TopBar quick-switcher with `{{var_name}}` interpolation and dynamic variables (`{{$uuid}}`, `{{$timestamp}}`, `{{$randomInt}}`).

#### UI & Ecosystem
- Shared `klpod221-ui` component library and typography/sizing tokens (`ControlSize`).
- Default **Lime** accent (`#84cc16` dark / `#65a30d` light) with Light / Dark mode toggle and accent color picker in **Settings -> Appearance**.
- Unified Settings modal (Appearance, HTTP Defaults, Shortcuts, About).
- Command Palette (`Ctrl+K`) and keyboard shortcuts (`Ctrl+Enter`, `Ctrl+S`, `Ctrl+T`, `Ctrl+W`, `Ctrl+B`, `Esc`).
- Cross-platform CI, packaging, and release automation (Linux `.tar.gz`/`.deb`/`.rpm`/`.AppImage`/`.flatpak`/AUR, macOS `.app.tar.gz`/`.dmg`, Windows `.zip`/`setup.exe`/`.msi`).
