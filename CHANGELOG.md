# Changelog

## 1.0.0 — 2026-12-20

First public v1 release, graduating the beta feature set.

### Terminal

- Modular Wayland/X11 window backends, with platform-specific clipboard, fonts and PTY transports.
- Linux-only release workflow: Debian, Fedora, Arch and Flatpak on x86_64/ARM64.
- GPU-only rendering with wgpu; automatic Vulkan/OpenGL adapter selection.
- Independent tabs with their own shell, directory, environment, scrollback and split layout.
- Compact numeric tab bar: no number for one tab, selected-tab highlight for multiple tabs.
- Nested horizontal/vertical splits, keyboard and mouse resizing, automatic font fitting and text reflow.
- Selection, clipboard integration, ANSI/truecolor text, configurable cursor and live JSON configuration.

### Visuals

- Classic text selection uses a 30%-opacity white layer while preserving original text colors, independently of window opacity.
- Tab and appearance highlights respect the theme's selection foreground for contrast.
- Native KGP 1.3 image protocol and `kyot img` CLI.
- Eleven built-in themes, a live appearance panel, transparency and compositor-supported blur.
- Supplied vector logo, a launch banner and the tagline **Your terminal. Your rules.**

### Desktop and responsiveness

- Consent-based default-terminal setup, with seven languages for the first-run question.
- KDE/Dolphin, xdg-terminal-exec and supported GSettings terminal preferences.
- Preferred-terminal helper for XFCE/Thunar, plus desktop-specific XDG terminal lists.
- Documented Wayland targets: Hyprland, Noctalia, Niri, Umbriel, GNOME, KDE Plasma, XFCE and Cinnamon; validation status is explicit.
- Working-directory and command arguments for terminal launchers.
- Batched PTY reads, coalesced wake-ups, hidden-tab repaint suppression and Mailbox presentation with FIFO fallback.

### Release and compatibility

- GitHub Actions matrix for Debian 13 and Fedora on native amd64/ARM64 runners, with source archives.
- Dedicated community Themes page, downloadable JSON palettes and a theme submission form.
- Version-neutral README and artwork.
- Updated English README, brand kit, release notes and theme gallery.
- MIT license for the project, included in binary and source distributions.
- Debian package, application/icon cache hooks and a package checksum file.
- Application version and Git tag: `1.0.0` / `v1.0.0`.
- Debian version: `1:1.0.0`. The epoch permits upgrades from internal beta versions numbered `3.x`; existing Git tags and history are preserved.
- Personal configuration and theme files are retained. No forced first-run reset.

### Boundaries

- Linux Wayland/X11 requires compatible graphics drivers; other native ports require their own validation.
- KGP is the only bundled image protocol. No GIF animation, `cover` scaling or per-image opacity.
- Compositor support and terminal application compatibility vary.

## Internal development history

Internal development history is retained locally as a backup. The public repository starts with the current source snapshot rather than the beta history.
