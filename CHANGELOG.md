# Changelog

## 1.3.3
- Added "Update all" button on the instance management screen: checks for updates on all installed mods and updates those that have new versions available.

## 1.3.2
- Fixed Ely.by login with authlib-injector/Yggdrasil integration: properly authenticates via the Ely.by authserver, stores access token + client token + API root, and adds authlib-injector as a Java agent at launch so Minecraft can use online-mode skins/capes and join online servers.
- Fixed username field: removed 16-character limit so emails and longer player names can be entered.
- Fixed account type toggle buttons in the login form to prevent accidental form submission.
- Refreshed Modrinth-style Discover UI with category icons, loader badges, environment (client/server) tags, larger result cards, top-right pagination, and sort/view pill selects.

## 1.3.1
- Ely.by login with authlib-injector/Yggdrasil integration: properly authenticates via the Ely.by authserver, stores access token + client token + API root, and adds authlib-injector as a Java agent at launch so Minecraft can use online-mode skins/capes and join online servers.
- Fixed username field: removed 16-character limit so emails and longer player names can be entered.
- Fixed account type toggle buttons in the login form to prevent accidental form submission.
- Refreshed Modrinth-style Discover UI with category icons, loader badges, environment (client/server) tags, larger result cards, top-right pagination, and sort/view pill selects.

## 1.3.0
- Ely.by login: sign in with your Ely.by username and password so your skin, cape and username carry into multiplayer; accounts are saved alongside offline ones.
- Discover page: new Categories filter on the right side alongside Minecraft version and loader, so you can browse modpacks by category (Fabric, Forge, adventure, tech, etc.).
- Polished UI: refined dark/light theme colors, better instance cards with install status tags, toast notifications, clearer download progress cards, and cleaner mod/result cards.
- Frontend tests: vitest + React Testing Library with unit tests for formatting, translations, HitCard and Pager; runs in CI on every push.

## 1.1.5
- Fixed Turkish characters (ğ, ş, ı, İ, ö, ü) appearing as garbled text (mojibake) in Minecraft when launched on Linux/XWayland with XMODIFIERS pointing at an unavailable input-method server.
- Added Turkish launcher interface and language setting; new instances start Minecraft with Turkish language when Turkish is selected.
- Forced UTF-8 encoding and locale settings for the game's Java process.

## 1.0.1
- Required dependencies are now installed with every mod, including dependencies that name an exact version, and the install message lists them.
- New "Fix missing dependencies" button scans installed mods and installs anything they need (for example Fabric API).
- Installing a mod that declares itself incompatible with an installed mod is blocked with a clear message.
- A missing dependency error now names the dependency instead of showing an id.

## 1.0.0
- Instances: create with the full Minecraft version list (newest to 1.8) and a loader picker; rename, duplicate, delete, open folder.
- Modrinth mods, resource packs and shader packs: search with sorting, paging and page size; install with required dependencies; update; remove with a warning.
- Discover page for modpacks with sorting, version and loader filters and numbered pages; one-click .mrpack install into a new instance.
- Downloads are SHA-512 verified and only accepted from trusted hosts.
- Light and dark themes, settings page.
- Ubuntu (.deb, .AppImage) and Windows (.msi, .exe) installers built by GitHub Actions.
