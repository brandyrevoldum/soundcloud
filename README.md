#### 1) Download and install Rust (Mac)
``` xcode-select --install ```

``` curl --proto '=https' --tlsv1.2 https://sh.rustup.rs -sSf | sh ```

#### 2) Update Rust
```
rustup update
```

#### 3) Check version
```
rustc --version
```

#### 4) Install Tauri CLI
```
cargo install tauri-cli
```

#### 5) Install Node.js if needed
```
https://nodejs.org/
```

#### 6) Run app in Dev mode
``` cargo tauri dev ```

#### 7) Run app in Release mode
``` cargo tauri build ``` --> Installer builds + binaries

``` cargo tauri build --bundles none ``` --> Only binaries

``` cargo tauri build --bundles none --debug ``` --> Only binaries + debug options

``` cargo tauri build --target universal-apple-darwin ``` --> Specify target

``` rustup target list ``` --> Available targets

### 8) Automatically create app icons
``` cargo tauri icon icon.png ```

### Features
- **Remembers the window**: size and position (`tauri-plugin-window-state`) and the last SoundCloud page you were on (`session.json` in the app config folder).
- **Outside links open in your browser**: gate.sc redirects, `target="_blank"` links and plain clicks on non-SoundCloud links (`src-tauri/src/links.rs`). Google/Apple/Facebook sign-in pop-ups stay in the app.
- **Mini player** (Player → Mini Player, `⌘⇧M`): a small always-on-top window with cover, title, artist, play/pause, previous/next, like and progress. Drag it anywhere; the ⤢ button goes back to the full window.
- **Dark theme** (Player → Dark Theme, `⌘⇧D`): CSS injected into soundcloud.com (`src-tauri/src/inject/dark.css`).
- **System theme and preferences** (Player menu): follow the OS theme, start in mini-player mode, enable track notifications, and choose orange, purple, or blue accents.
- **Playback controls**: seek and volume sliders, shuffle, repeat, media-key support, keyboard shortcuts, and a system tray menu.

Security: the SoundCloud page can only call `report_player_state` (`capabilities/soundcloud.json`); the overlay has a strict CSP and the asset protocol is off.
