# Changelog

All notable changes to **KReq** will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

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
