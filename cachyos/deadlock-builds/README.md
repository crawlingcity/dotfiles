# deadlock-builds

Lightweight, TOS-safe Rust companion watcher for Valve's **Deadlock**.
Tails Deadlock's native `-condebug` `console.log` file (no memory reading, no code injection), opens the chosen hero's **Buildlocker** page (`https://buildlocker.gg/builds/hero/{slug}`) in **Ladybird**, and copies the build ID to your clipboard (`wl-copy` / `xclip` / `xsel`) so you can paste it manually inside Deadlock.

## Steam Setup

Add the following to Deadlock's Steam **Properties → General → Launch Options**:

```text
-condebug -conclearlog
```

## Build ID Lookup

When a hero is detected, `deadlock-builds` opens `https://buildlocker.gg/builds/hero/{slug}` in Ladybird immediately and resolves the build ID in this priority order:

1. **Pinned ID** under `[hero_build_ids]` in `~/.config/deadlock-builds/config.toml` (instant, no network).
2. **Exact Buildlocker `"Open build page"` link** by rendering the hero page in headless Ladybird (`--headless=manual --temporary-profile --devtools`) and reading the `/builds/build/<id>` link from the DOM.
3. **Optional Statlocker API** (`STATLOCKER_API_KEY`) or **public Deadlock API** (`api.deadlock-api.com`) fallback if headless rendering fails.

## Usage

```bash
# Start watching (opens Buildlocker hero page in Ladybird + copies build ID)
deadlock-builds

# Open the direct build page (https://buildlocker.gg/builds/build/<id>) instead of the hero overview
deadlock-builds --open-build-page

# Also trigger when swapping heroes in the Hideout (default is match + sandbox only)
deadlock-builds --trigger all

# Test opening Paige and copying her build ID right now
deadlock-builds open paige

# Dry-run without launching Ladybird or touching your clipboard
deadlock-builds --dry-run open paige

# Preview all 44 hero URLs
deadlock-builds heroes

# Generate a documented config file at ~/.config/deadlock-builds/config.toml
deadlock-builds init-config
```

## Tab Reuse

By default, `deadlock-builds` reuses your existing Buildlocker tab in Ladybird instead of opening a new tab every match by navigating it over Ladybird's localhost-only `--devtools=6000` server (`127.0.0.1:6000`).

Make sure Ladybird is launched with `--devtools=6000` (e.g. in `~/.local/share/applications/org.ladybird.Ladybird.desktop`):

```ini
Exec="/home/crawling/.local/opt/ladybird/Ladybird.AppImage" --devtools=6000 %U
```

Pass `--new-tab` (or set `reuse_tab = false` in `config.toml`) to disable tab reuse.

## Auto-start (systemd user service)

```bash
cp contrib/deadlock-builds.service ~/.config/systemd/user/
systemctl --user daemon-reload
systemctl --user enable --now deadlock-builds.service
journalctl --user -u deadlock-builds.service -f
```
