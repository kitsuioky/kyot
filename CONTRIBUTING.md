# Contributing to Kyot

Thanks for helping improve Kyot.

## Themes

See [Themes](THEMES.md). You can submit through the theme issue form without
setting up Rust. For a pull request, add the theme JSON and a preview, then run:

```bash
python3 scripts/check-themes.py
```

## Code

Kyot has modular native backends. Please preserve the single GPU renderer per window,
independent shell tabs, live themes and the existing configuration format.

```bash
cargo test --release --locked
# From a native Wayland session with a graphics driver:
cargo test --release --locked -- --ignored --test-threads=1
```

CI targets Linux only: Debian 13/Fedora on amd64 and ARM64, plus Flatpak.
See [platform architecture and limitations](docs/PLATFORMS.md) and
[build validation](docs/CI.md). A configured job is not a successful run.

Do not add credentials, personal dotfiles, binary packages or build caches.
Contributions are distributed under the project's [MIT license](LICENSE).
