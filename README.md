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