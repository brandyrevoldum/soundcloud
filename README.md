# SoundCloud Desktop

A lightweight SoundCloud desktop client built with [Tauri 2](https://tauri.app/), Rust, SolidJS, and Vite. It keeps SoundCloud in a native desktop window and adds a mini player, desktop preferences, a system tray menu, and window-state persistence.

> This is an independent community project and is not affiliated with or endorsed by SoundCloud. SoundCloud and its logo are trademarks of SoundCloud.

## Features

- SoundCloud in a native desktop window
- Mini player with playback controls, artwork, progress, volume, and drag-to-move
- Resizable mini and normal windows
- Restores window size, position, and the last SoundCloud page
- Dark theme with system-theme support
- Orange, purple, and blue accent colors
- System tray controls for showing the app, toggling mini-player mode, and playback
- Play/pause, next, previous, shuffle, repeat, seek, and volume controls
- Media key support through the browser Media Session API
- External links open in the default browser while SoundCloud and supported sign-in pop-ups remain in-app
- Optional track notifications

## Screenshots

Screenshots can be added under `docs/screenshots/` and referenced here, for example:

```markdown
![Main window](docs/screenshots/main-window.png)
![Mini player](docs/screenshots/mini-player.png)
```

The repository currently includes the application icon in [`src-tauri/icons/icon.png`](src-tauri/icons/icon.png), but does not check in generated desktop screenshots. This keeps screenshots platform-specific and avoids documenting a stale UI state.

## Requirements

The development workflow currently targets macOS.

- macOS with Xcode Command Line Tools
- Rust stable via [rustup](https://rustup.rs/)
- Node.js 20 or newer and npm
- Tauri CLI

Install the prerequisites:

```bash
xcode-select --install
curl --proto '=https' --tlsv1.2 https://sh.rustup.rs -sSf | sh
rustup update
rustc --version
node --version
npm --version
cargo install tauri-cli
```

## Run locally

Clone the repository and start the desktop app:

```bash
git clone <your-repository-url>
cd soundcloud
cargo tauri dev
```

Tauri runs the Vite development server in `src-ui/` and loads it into the native window. The development server uses port `3000`; stop any other process using that port before starting the app.

## Build a release

Build the platform installer and application bundles:

```bash
cargo tauri build
```

Build only the binaries without installers:

```bash
cargo tauri build --bundles none
```

Build debug bundles:

```bash
cargo tauri build --bundles none --debug
```

For a universal macOS build, install both Apple Silicon and Intel Rust targets, then run:

```bash
rustup target add aarch64-apple-darwin x86_64-apple-darwin
cargo tauri build --target universal-apple-darwin
```

## Development commands

Run the frontend by itself:

```bash
cd src-ui
npm ci
npm run dev
```

Build the frontend:

```bash
npm --prefix src-ui ci
npm --prefix src-ui run build
```

Run Rust checks and tests:

```bash
cargo check --manifest-path src-tauri/Cargo.toml
cargo test --manifest-path src-tauri/Cargo.toml
```

Generate application icons from a source image:

```bash
cargo tauri icon path/to/icon.png
```

## Project structure

```text
.
├── src-ui/                 SolidJS overlay and frontend controls
│   ├── src/                Components, styles, and Tauri commands
│   └── package.json        Frontend scripts and dependencies
├── src-tauri/              Rust host application
│   ├── src/lib.rs          Window, tray, commands, and app state
│   ├── src/links.rs        Navigation and external-link policy
│   ├── src/session.rs      Persistent preferences and window state
│   ├── src/inject/         SoundCloud page injection and theme CSS
│   ├── capabilities/       Tauri permissions for each webview
│   └── tauri.conf.json5    Tauri build and window configuration
└── README.md
```

## Architecture

The app has one native window with two child webviews:

1. `background` loads SoundCloud and receives the minimal remote capability needed to report playback state.
2. `overlay` loads the local SolidJS interface used for the mini player and error/loading states.

The Rust layer owns native window transitions, tray events, persistence, navigation policy, and the command boundary. The injected page script reads SoundCloud's current playback state and exposes narrowly scoped playback actions to the Rust host.

When adding a new Tauri command, update all of these places:

1. The command function in `src-tauri/src/lib.rs`.
2. The command list in `src-tauri/build.rs`.
3. The appropriate capability file in `src-tauri/capabilities/`.
4. The frontend wrapper in `src-ui/src/lib/player.ts`, if the UI needs it.

## Security notes

- The remote SoundCloud webview is granted only the reporting commands in [`capabilities/soundcloud.json`](src-tauri/capabilities/soundcloud.json).
- The local overlay has its own restrictive CSP in [`tauri.conf.json5`](src-tauri/tauri.conf.json5).
- Do not add credentials, API keys, cookies, signing certificates, or provisioning profiles to the repository.
- Keep `session.json` outside the repository; it is written to the app's OS-specific configuration directory at runtime.
- Use `npm ci` for reproducible dependency installation when building from CI or a clean checkout.
- Review any new remote URL or Tauri permission carefully before merging it.

Before publishing, verify that these files are not staged:

```bash
git status --short --ignored
git diff --cached --check
```

## Contributing

1. Create a branch for your change.
2. Keep frontend and Rust changes focused and explain behavior changes in the pull request.
3. Run the frontend build, Rust checks, Rust tests, and `git diff --check`.
4. Test both normal and mini-player modes, including resizing, closing/reopening, tray actions, dark theme, and external links.
5. Do not commit generated directories, local configuration, secrets, or release signing material.

## License

No license has been selected for this repository yet. Add a `LICENSE` file before accepting external contributions or publishing the project as open source.
