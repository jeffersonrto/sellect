# sellect 🚧

Instant word translation and dictionary popup for Linux.

Select text, get the translation near your screen.

Designed for people studying languages while reading books, PDFs, browser pages, or code.

No copying text manually.  
No context switching.

<img src="image.png" />

## Installation

Fedora example:

```
sudo dnf install gtk4-devel gtk-layer-shell-devel wl-clipboard translate-shell pkgconf-pkg-config
```

For other distros, install equivalents:

- [GTK4](https://www.gtk.org/)
- [gtk-layer-shell](https://github.com/wmww/gtk4-layer-shell)
- [wl-clipboard](https://github.com/bugaevc/wl-clipboard)
- [translate-shell](https://github.com/soimort/translate-shell)
- [Rust](https://rustup.rs/)

Build:

```
cargo install --path crates/daemon
cargo install --path crates/cli
cargo install --path crates/overlay
```

## Usage

Bind a shortcut in your compositor/window manager.

Example for niri:

```
Mod+Alt+1 { spawn "sellect lookup --show"; }
```

Run:

```
sellectd
```

Workflow:

1. Select text
2. Press shortcut
3. Popup appears instantly

### Overlay controls

Inside the popup:

| Key           | Action                   |
| ------------- | ------------------------ |
| Enter         | Copy translation + close |
| Shift + Enter | Pin/unpin popup          |
| Esc           | Close                    |

🚧....
