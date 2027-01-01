# BlockMC

**Mod and modpack manager for Minecraft Java Edition**, built with Tauri 2, Rust, and React/TypeScript.

![BlockMC Screenshot](https://github.com/itsardazorlu-a11y/blockmc-modD/raw/main/src/styles/assets/screenshot.png?raw=true)

*Available on: Ubuntu/Debian Linux, Windows*

---

## 📦 Release v1.3.8

**New in this release:**

- **"Update All"** button on instance management screen — checks for updates on all installed mods and updates those with new versions available (skips if fewer than 3 updates, suggests manual clicking instead)
- **Ely.by login** with full authlib-injector/Yggdrasil integration: authenticates via `https://authserver.ely.by/auth/authenticate`, stores `access_token` + `client_token` + `api_root`, and injects authlib-injector as a Java agent at launch so Minecraft can use online-mode skins/capes and join online servers
- **Username field** — removed 16-character limit; now accepts emails and longer player names
- **Login form** — toggle buttons fixed to prevent accidental form submission
- **Discover page** — refreshed Modrinth-style layout with left sidebar filters (version search, loader chips, environment tags, category icons with images), larger result cards showing environment/tags/loaders/downloads/followers, top-right pagination, and sort/view pill selects
- **Backend** — environment filtering in modpack search, fixed Modrinth category metadata, added `date_modified`, `client_side`, `server_side` fields to search results
- **Forge & NeoForge installation** — Forge and NeoForge loaders now supported alongside Vanilla, Fabric, and Quilt
- **Version synchronization** — installer assets now correctly match the release tag (v1.3.8)
- **Settings update check** — "Check for updates" button in Settings header with toast notifications
- **Copy data folder path** — clipboard button added to Settings → Your data section
- **Interactive panels** — hover effects on settings panels for better UI feedback

**Installers (v1.3.8):**

- `BlockMC_1.3.8_amd64.deb` & `BlockMC_1.3.8_amd64.AppImage` (Ubuntu/Debian)
- `BlockMC_1.3.8_x64-setup.exe` & `BlockMC_1.3.8_x64_en-US.msi` (Windows)
- `BlockMC-1.3.8-1.x86_64.rpm` (RPM-based)

**Full changelog:** [CHANGELOG.md](CHANGELOG.md)

---

## ✨ Features

### Instance Management

- Create, rename, duplicate, and delete isolated Minecraft instances
- Each instance has its own Java version, memory settings, and mod list
- Modrinth mod/resourcepack/shader search with sorting, paging, and filter chips
- One-click `.mrpack` installation into new instances
- SHA-512 verified downloads from trusted Modrinth hosts

### Modrinth Browsing

- **Discover page** — Modrinth-style modpack browser with category filters
- Version & loader filters (Fabric, Forge, NeoForge, Quilt)
- Environment tags (Client-only, Server-only, Both)
- Category pills with icons (Adventure, Optimization, Technology, etc.)
- Search bar, sort-by (relevance/downloads/follows/newest/updated), view size (10/20/30/50)
- Top-right numbered pagination

### Authentication

- **Offline accounts** — just type a player name, worlds keep their data
- **Ely.by login** — sign in with username/password; skin, cape, and username carry into multiplayer
  - Authenticated via `https://authserver.ely.by/auth/authenticate`
  - Tokens stored and injected via authlib-injector Java agent
  - **Now supports email addresses** in addition to usernames
- Multiple accounts saved; one active at a time

### UI & Polish

- Dark and light themes with refined color palette
- Instance cards with install status tags (Ready / Installing / Failed)
- Toast notifications for install progress and errors
- Clear download progress cards with speed badges
- Result cards showing environment tags, categories, loaders, downloads/followers

### Cross-Platform

- **Ubuntu/Debian**: `.deb`, `.AppImage`, `.rpm` packages
- **Windows**: `.msi`, `.exe` installers
- Built with Tauri 2 + Rust backend + React frontend

---

## 🚀 Quick Start

### Download

Pre-built installers are available on the [GitHub Releases page](https://github.com/itsardazorlu-a11y/blockmc-modD/releases).

### First Run

1. Install the `.deb` or `.exe` package
2. BlockMC will start and prompt for account login
3. Choose "Offline account" to start without logging in, or "Ely.by account" to sign in
4. Create a new instance via the Library screen
5. Browse modpacks via Discover, or add mods manually

### Launching

- Select an instance from the Library screen
- Press **Play** — BlockMC will detect Java, apply the correct launch arguments, and start the game
- For Ely.by accounts, authlib-injector ensures skins/capes work in multiplayer

---

## 🛠️ Development

### Prerequisites

- Rust (toolchain via `rustup`)
- Node.js 20+ (via `nvm` or system install)
- Tauri CLI: `cargo install tauri-cli`

### Setup

```bash
# Clone the repo
git clone https://github.com/itsardazorlu-a11y/blockmc-modD.git
cd blockmc-modD

# Install dependencies
npm install       # frontend
cargo install     # backend (first time only)

# Run development mode
npm run dev       # Vite dev server
# In another terminal:
cargo tauri dev   # Tauri development build
```

### Available Scripts

| Script | Description |
|--------|-------------|
| `npm run dev` | Start Vite dev server |
| `npm run build` | Produce production build |
| `npm run typecheck` | Run `tsc --noEmit` |
| `npm run test:frontend` | Run vitest unit tests (15 tests) |
| `cargo test -p blockmc-core` | Run 50 Rust unit tests |
| `cargo check -p blockmc` | Check Tauri build |
| `./scripts/check.sh` | Run full pre-release checklist |
| `npm run check` | Equivalent to `scripts/check.sh` |

### Project Structure

```
src/              # React frontend (pages, components, styles)
crates/blockmc-core/  # Rust core logic (launcher, account, modrinth API)
src-tauri/        # Tauri bridging (commands, API exposure)
package.json      # Frontend dependencies & scripts
```

### Adding a Feature

1. **Frontend** — edit React/TypeScript in `src/pages/` or `src/components/`
2. **Backend** — add Tauri command in `src-tauri/src/lib.rs`, implement in `crates/blockmc-core/src/`
3. **API** — expose via `src/api.ts` and `src-tauri/src/lib.rs`
4. **Test** — add vitest tests in `src/*.test.{ts,tsx}`, Rust tests in `crates/blockmc-core/src/`


---

## 📋 Development Rules

These rules govern all BlockMC releases and contributions:

### Release Rules

1. **Never reuse tags** — Each release gets its own unique tag (e.g., `v1.3.8`, `v1.3.9`). Never push a new release on an existing tag.
2. **Update README.md before every release** — Release notes, installer names, and version numbers must be synchronized with the tag.
3. **Ask before pushing** — Always confirm before pushing commits or tags to `origin/main` and creating GitHub releases.
4. **Version synchronization** — `Cargo.toml`, `tauri.conf.json`, git tag, and installer asset names must all match the release version.
5. **Installers** — All 5 installers built by CI: `.deb`, `.AppImage`, `.rpm` (Ubuntu/Debian), `.msi`, `.exe` (Windows).

### General Development Rules

1. **Inspect the current repository** before changing anything.
2. **Preserve the existing architecture** — Tauri 2 + Rust + React/TypeScript.
3. **Do not replace working functionality** unnecessarily.
4. **Implement real functionality**, not mockups or placeholder buttons.
5. **Every frontend feature** must connect to a working backend operation.
6. **Use official APIs** and supported authentication flows.
7. **Never hardcode credentials**, API keys, or secrets.
8. **Protect user data**, account tokens, and Minecraft worlds.
9. **Add meaningful Rust and frontend tests.**
10. **Keep documentation and version information** synchronized.
11. **Do not silently remove** existing functionality.
12. **Run all relevant tests and builds** before declaring a feature complete.
13. **Report anything blocked** by external credentials, API access, or platform limitations.

### Pre-Release Checklist

- [ ] `npm run typecheck` passes
- [ ] `./scripts/check.sh` passes (frontend + Rust tests)
- [ ] All 5 installer assets match the tag version
- [ ] README.md updated with release notes
- [ ] Version files (`Cargo.toml`, `tauri.conf.json`) match tag
- [ ] Git tag created and pushed to `origin`
- [ ] GitHub Release published with release notes

---

## 📄 License

GPL-3.0-or-later — [See LICENSE](LICENSE) for details.

---

## 📬 Contact

- GitHub: [https://github.com/itsardazorlu-a11y/blockmc-modD](https://github.com/itsardazorlu-a11y/blockmc-modD)
- Issues: [GitHub Issues](https://github.com/itsardazorlu-a11y/blockmc-modD/issues)

---

*BlockMC is not affiliated with Modrinth, Mojang, or Microsoft.*