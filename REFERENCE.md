<p align="center">
  <img src="docs/branding/kyot-banner.svg" alt="Kyot — Your terminal. Your rules." width="100%">
</p>

# Kyot · Reference

**Your terminal. Your rules.**

A GPU terminal with **independent tabs, split panes and native inline images**.

Built in Rust, Kyot gives your command line room to breathe: keep separate shells in one window, shape your layout with flexible splits, and make it yours with live themes, transparency and supported-compositor blur. **KGP 1.3** brings real images into the terminal alongside your text.

**Rust + wgpu · [MIT](LICENSE)**

Made by [kitsuioky](https://github.com/kitsuioky). See the [changelog](CHANGELOG.md), [brand kit](docs/BRANDING.md) and [contribution guide](CONTRIBUTING.md).

**Explore:** [Themes](THEMES.md) · [Releases](https://github.com/kitsuioky/kyot/releases) · [Linux support](#linux-support) · [Commands](#commands) · [Tabs](#tabs) · [Shortcuts](#default-keybindings) · [Images](#images-and-kgp-13) · [Contribute](CONTRIBUTING.md)

## Features

- GPU-only rendering with **wgpu**, with FreeType fonts loaded on demand.
- Transparency and compositor-supported blur, including when launched as plain `kyot`.
- Independent terminal tabs in one window; each starts its own shell and retains its own folder, output and splits.
- Vertical and horizontal split panes, nested layouts, keyboard and mouse resizing.
- Automatic font fitting when windows or panes become small.
- JSON configuration and themes with live reload.
- 11 built-in themes: `classic`, `dracula`, `tokyo-night`, `catppuccin-mocha`, `catppuccin-latte`, `gruvbox-dark`, `nord`, `one-dark`, `solarized-dark`, `solarized-light` and `monokai`.
- Built-in appearance panel for theme, transparency, blur and blur strength.
- Native inline images via **KGP 1.3** (`kyot img`).
- Configurable font, cursor shape, scrollback, keybindings and window options.
- Selection, copy/paste and scrollback.
- Kyot SVG application icon and desktop entry with terminal integration metadata.
- First-run prompt to make Kyot the default terminal for Dolphin/KDE and other supported file managers.
- `--workdir` support for **Open Terminal Here** actions.

## Downloads

**[Download Kyot from Releases →](https://github.com/kitsuioky/kyot/releases)**

Choose your distribution and architecture. Installation instructions, checksums and known limitations are included in the release notes.

## Linux support

Linux supports Wayland and X11, with Vulkan or OpenGL. Windows and macOS
are not release targets. See the README for current platform status. CPU
rendering is not supported.

| Distribution target | Architectures | Automated validation | Desktop / GPU testing |
| --- | --- | --- | --- |
| Debian 13 | amd64, ARM64 | Native build and non-graphical tests | Local amd64 Wayland/GPU tests passed; ARM64 not tested interactively |
| Fedora (current) | amd64, ARM64 | Native build and non-graphical tests | Not tested interactively |

These are support targets, not a claim of universal compatibility. See the [actual build results](https://github.com/kitsuioky/kyot/actions/workflows/build.yml) and [build coverage](docs/CI.md). Derivatives and older distributions are not validated. Source archives are also available in Releases.

### Linux desktop integrations

Kyot uses Wayland `xdg-shell` or X11, standard scale/resize handling and window
identity **`kyot`**. It does not require a particular compositor. The table below
records the earlier Wayland-specific integration targets; X11 is now also
available. Blur is optional and normal startup does not edit global compositor
configuration. Set `KYOT_KWIN_GLOBAL_BLUR=1` only to explicitly opt into the legacy
global KWin blur-strength adjustment.

| Environment | Compatibility target | Validation / integration |
| --- | --- | --- |
| **Hyprland** | Native Wayland window, tiling, fractional scaling and transparency | Targeted; not run locally. Launch as `kyot`; compositor rules match app ID `kyot`. |
| **Noctalia** | Works through the Wayland compositor underneath the shell | Noctalia is a shell, not a compositor. Targeted with Hyprland/Niri/Umbriel; not run locally. |
| **Niri** | Native Wayland window, scrolling tiling and transparency | Targeted; not run locally. App ID `kyot`; no workspace-IPC dependency. |
| **Umbriel** | Native Wayland window, tiling and compositor-controlled effects | Targeted; not run locally. App ID `kyot`; optional blur rule documented below. |
| **GNOME** | **Wayland session only**, including client-side decorations | Targeted; not run locally. GSettings where supported and xdg-terminal-exec; file-manager actions vary. |
| **KDE Plasma** | **Wayland session only** | Used locally; native Wayland tab/split lifecycle test passed. KWin blur and Dolphin terminal preferences. |
| **XFCE** | Wayland or X11 | Targeted; not run locally. Preferred-terminal helper included for XFCE/Thunar. |
| **Cinnamon** | Wayland or X11 | Targeted; not run locally. Supported terminal GSettings schema and xdg-terminal-exec. |

“Targeted” is not a claim of testing every compositor/version. Transparency requires compositor and GPU support. Kyot directly requests blur through the KWin protocol; on other compositors, use their own window rules where available. Noctalia does not itself add a blur protocol to Kyot. See [Wayland setup and compositor examples](docs/WAYLAND.md).

A package is not automatically portable to every distribution. Older libraries may require a source build, independently of the desktop. CLI-only commands (`--version`, `img`, `--help`) do not open a window.

## Commands

```bash
kyot                              # Open the terminal with your shell
kyot --gpu                        # Compatibility alias: GPU is always enabled
kyot -e bash                      # Open with a specific shell
kyot -e sh -c 'printf "Hello!\n"; exec sh'
kyot --workdir /path/to/project   # Open the shell in this directory
kyot --workdir=/path/to/project   # Equivalent --workdir syntax
kyot --set-default-terminal       # Configure Kyot as the default user terminal
kyot --version                    # Print the version and KGP revision
kyot --help                       # Show command-line help
kyot --config-dir                 # Print the configuration/themes directory
kyot --reflow-test                # Diagnostic for text reflow after resizing
```

Offscreen snapshot diagnostics render without opening a window (useful for tests and screenshots; a compatible graphics adapter is still required):

```bash
kyot --snapshot /tmp/out.rgba --cols 80 --rows 24 --wait 1500 \
  -e sh -c 'printf "Hello, Kyot!\n"'
# Optional two-pane diagnostic: --split v (vertical) or --split h (horizontal)
```

GPU rendering is always enabled. `--gpu` is accepted for older launchers, `--low-memory` reports that the CPU mode was removed, and `KYOT_RENDERER` no longer selects a backend.

## Default terminal and file managers

On the **first interactive launch**, Kyot displays a short default-terminal question with **Yes / No** options, without explanatory paragraphs. The dialog follows the system message language (`LC_ALL`, `LC_MESSAGES`, `LANG`, and the `LANGUAGE` preference list), with Portuguese, English, Spanish, French, German, Italian and Russian translations and an English fallback. This localization covers the first-run question, not the entire appearance panel or CLI. Use the arrow keys or Tab to choose, Enter to confirm, `Y`/`S` to accept, `N` to decline, or Esc to continue without changing anything. The answer is recorded as `setup_done` in `~/.config/kyot/config.json`, so the dialog is shown only once.

Choosing **Yes** configures the current user, not the whole machine:

- **KDE / Dolphin**: writes `[General] TerminalApplication=kyot` and `TerminalService=kyot.desktop` to `kdeglobals`, preserving unrelated keys, and refreshes the KDE service cache when `kbuildsycoca6` is available. Dolphin's **Open Terminal Here** and other KIO terminal actions can then launch Kyot in the selected directory. `-e` also supports KIO actions that request a command.
- **xdg-terminal-exec**: puts `kyot.desktop` first in `~/.config/xdg-terminals.list`, preserving other entries and comments. The desktop entry declares `X-TerminalArgExec=-e` and `X-TerminalArgDir=--workdir=` so compatible launchers can pass commands and directories.
- **GNOME / Cinnamon / MATE**: when their terminal GSettings schemas are installed, sets the terminal command to `kyot` and the execution argument to `-e`.
- **XFCE / Thunar**: installs a Kyot helper in the user's `xfce4/helpers` data directory and sets only `TerminalEmulator=kyot` in `xfce4/helpers.rc`, preserving other preferred applications. A Wayland session remains required.

Choosing **No** does not modify KDE, XDG or desktop settings. To apply the same setup manually later, run:

```bash
kyot --set-default-terminal
```

The application-menu entry and file-manager actions start `kyot`, which always uses GPU rendering. `--workdir DIR` and `--workdir=DIR` select the initial shell directory explicitly. Without `--workdir`, Kyot inherits its launch directory, which is how KIO opens **Open Terminal Here** in the current Dolphin folder. File managers with hard-coded Konsole actions may need their own setting changed to a generic terminal action.

## GPU rendering and memory

Kyot uses **wgpu** exclusively, automatically considering Vulkan and OpenGL adapters. Force one with `KYOT_GPU_BACKEND=vulkan kyot` or `KYOT_GPU_BACKEND=gl kyot` when troubleshooting. If no compatible adapter is available, startup fails rather than switching to a CPU terminal renderer. Fonts and styles are opened and rasterized on demand through FreeType.

| Resource | Limit |
| --- | --- |
| KGP transfer | 32 MiB Base64 |
| Decoded image cache | 768 MiB per pane maximum |
| Image dimensions | Up to 4096 × 4096 pixels |
| Single decode allocation | 128 MiB |
| Scrollback | Line limit configured in `config.json` |

Old images may be discarded to stay within the image budget. `kyot img --clear` frees decoded image data. GPU driver allocations can increase RAM use; the old CPU-mode measurements and below-40-MB target do not describe this GPU-only release.

Measure RSS using a temporary configuration (your personal settings are not modified):

```bash
python3 scripts/measure-memory.py --limit-mb 200
python3 scripts/measure-memory.py --scenario history --limit-mb 200
```

The script reports sampled RSS and kernel peak RSS for the parent process, excluding shell/child processes and compositor memory. The threshold is a test parameter, not a memory guarantee.

Transparency follows theme/window opacity and compositor support. Direct blur requests use `org_kde_kwin_blur_manager` on **KWin Wayland**. Other compositors may apply their own blur rules independently; there is no universal blur integration in this build.

### Tab and split responsiveness

Kyot batches already-available PTY output without waiting to fill a buffer, coalesces reader wake-ups, consumes pending output before drawing, and avoids repainting the visible tab for hidden-shell output. On GPUs/compositors supporting it, tear-free **Mailbox** presentation replaces queued stale frames rather than waiting behind them; **FIFO** remains the fallback.

Earlier development measurements found tab/split creation in a few milliseconds and the first Bash/Fastfetch prompt near 100 ms. Those historical measurements are not benchmarks of every Wayland compositor or latency guarantees: shell scripts, disk access, graphics drivers and system load still affect startup.

Optional diagnostics log tab/split creation, relayout, shell spawning and the first shell-supplied title, without logging terminal contents:

```bash
KYOT_TRACE_LATENCY=1 kyot
# Exercise native Wayland tabs and splits, without X11:
python3 scripts/test-wayland.py
```

## Tabs

With a single tab, no tab number is shown. With multiple tabs, the top bar shows only compact numbers and highlights the current tab, without shell names, titles or close labels. The **+** button remains available. Each new tab starts a separate shell in the current pane's folder; later directory or environment changes stay in that shell. Tabs have no connection to KDE/desktop workspaces. They share one window and GPU renderer, while keeping separate terminal contents, scrollback and split layouts. Background shells keep running and their output is consumed even when their tab is hidden.

- **Ctrl+Shift+T** or **+**: new tab.
- **Ctrl+PageDown / Ctrl+PageUp**: next / previous tab.
- **Alt+1 … Alt+9**: select a tab by its current position.
- Click a tab to select it; scroll over the bar to cycle. When many tabs are open, the bar pages to keep the selected tab visible.
- **Ctrl+Shift+Q**, or middle-click on a number: close that tab and terminate its shells. Other tabs remain open.
- **Ctrl+Shift+W** closes only the focused pane. Exiting the last shell in a tab closes that tab; the window closes only after the last tab is closed.

Tab numbers remain stable until their tabs are closed. The window title can still follow the active shell/program. The shortcuts use `keybindings.new_tab`, `close_tab`, `next_tab` and `previous_tab`; Alt+number selection is fixed. Theme, opacity and font zoom are shared across tabs. Hidden tabs are resized when selected again. More tabs still use memory for additional shells and terminal buffers.

## Panes, resizing and reflow

### Default keybindings

| Action | Shortcut |
| --- | --- |
| New tab | `Ctrl+Shift+T` |
| Close tab (all its panes) | `Ctrl+Shift+Q` |
| Next / previous tab | `Ctrl+PageDown` / `Ctrl+PageUp` |
| Select tab by position | `Alt+1` … `Alt+9` |
| Split vertically | `Ctrl+Shift+F` |
| Split horizontally | `Ctrl+Shift+G` |
| Close pane | `Ctrl+Shift+W` |
| Move focus between panes | `Ctrl+Shift+Arrows` |
| Resize focused pane | `Ctrl+Alt+Arrows` |
| Copy selection | `Ctrl+Shift+C` |
| Paste | `Ctrl+Shift+V` |
| Increase font size | `Ctrl++` or `Ctrl+=` |
| Decrease font size | `Ctrl+-` |
| Reset font size to automatic/configured size | `Ctrl+0` |
| Open the appearance panel (theme, blur, opacity) | `Ctrl+Shift+P` |

Copy and paste use `wl-clipboard`; install it on your distribution. Primary-selection paste also needs the corresponding compositor protocol. No X11 clipboard helper is launched. Except for Alt+number tab selection, shortcuts can be changed in the `keybindings` object of `config.json`.

### Resizing panes with the mouse

Hover over the gap between two panes: the cursor changes to indicate the resize direction. **Hold the left button and drag the divider** to resize; release to finish. This works on vertical, horizontal and nested splits without sending the drag to the program running in the terminal. Every pane keeps a minimum area.

New splits keep at least 36 columns × 18 rows at the minimum font size, avoiding layouts too small for terminal applications. If another split does not fit, the shortcut does not create an unusable pane. You can focus a larger pane and split it instead.

Resize events are grouped into roughly 16 ms intervals, reuse already loaded fonts, and avoid rebuilding all history on height-only changes. During a drag the font stays stable; automatic fitting is recalculated on release. Width changes still require text reflow. On copy, automatic line wraps do not become newlines in the pasted text; explicit newlines are preserved.

### Automatic font fitting

When the window is reduced by the window manager or panes are split, Kyot automatically reduces the font down to the configured minimum. When the window grows again, the font returns to its base size without accumulating reductions. Keyboard shortcuts apply a temporary adjustment over that size; `Ctrl+0` removes it.

The size is shared across panes: the smallest pane determines the adjustment. By default Kyot tries to preserve room for **80 columns and at least 18 rows**, respecting a **6 point** minimum. Actual cell dimensions are checked after fitting, including rounding at small font sizes. In areas that are still too small, normal paragraph wrapping continues to apply. Text is reflowed and the shell receives the new dimensions; KGP images also update their reserved space so they do not grow over the prompt.

In `config.json`:

```json
{
  "font": {
    "family": "monospace",
    "size": 12.0,
    "auto_fit": true,
    "min_size": 6.0,
    "fit_columns": 80,
    "fit_rows": 18
  }
}
```

Set `"auto_fit": false` to keep only manual font adjustments. The shortcuts are configurable through `keybindings.font_increase`, `font_decrease` and `font_reset`; for the `+` key use the name `plus`, e.g. `ctrl+shift+plus`.

### Logos, tables and images during resize

Outputs that move the cursor back to draw columns beside a logo, such as Fastfetch, are not ordinary paragraphs. Kyot preserves those line positions and considers their width when fitting the font. If even the minimum font cannot show everything, the clipped part returns when the pane is enlarged, as long as that line has not been replaced by new output. Normal text still wraps automatically.

This also applies when a tool **starts in an already narrow pane**: addressed columns use a bounded virtual row of up to 1024 cells instead of wrapping to column zero and overwriting the logo on the next line. Closing panes with `Ctrl+Shift+W` lets the enlarged pane reveal the complete content.

Inline KGP images (at the beginning of a line, with cursor advancement) reserve their rows and keep the following text and prompt synchronized when the font, window or splits change. Whitespace belonging to an image is not treated as a paragraph. Images and the text following them are repositioned together. Text and images are clipped to each pane's bounds, including in GPU mode. When a pane is created, the shell starts only after the size and font have been adjusted, preventing startup tools from drawing into a temporary width.

After upgrading, close and reopen Kyot. Output that was already generated incorrectly by an older version cannot be reconstructed; run Fastfetch or the image command again to test.

## Appearance and themes

The built-in `classic` theme uses a black background and traditional ANSI colors. The other built-in themes provide well-known terminal palettes. Choose `"theme": "classic"` in `config.json` for traditional ANSI colors. To keep bold text without promoting colors 0–7 to bright colors 8–15, set `"bold_as_bright": false` inside `font`.

Classic text selection is a **white layer at 30% opacity that preserves the text's original colors**. No color inversion is applied. It blends over the existing background without changing normal window transparency. Existing theme files are preserved on installation; set `"selection_background": "#ffffff"`, `"selection_foreground": ""` and `"selection_opacity": 0.3` in your active theme to apply the same appearance. `selection_opacity` is clamped to 0–1; themes without this field keep an opaque selection.

Kyot applies opacity and blur to the default background, while explicit ANSI/RGB backgrounds remain opaque to preserve palette values. Kyot does not change your theme automatically when opening or closing panes.

### Appearance panel

Press `Ctrl+Shift+P` (configurable through `keybindings.appearance`) to open the panel inside the window. Use `↑`/`↓` to choose a row and `←`/`→` to change its value:

- **Theme**: cycles through themes found in `themes/`, including theme-pack subfolders.
- **Blur**: turns compositor-supported blur on/off.
- **Strength**: blur strength from 1 to 15 in steps of 1. Kyot's `blur_strength` runs from 0.0 to 1.0 and maps to KWin's global Blur effect strength (`kwinrc [Effect-blur] BlurStrength`), applied immediately. Because KWin's value is global, it also affects blur in other KDE programs; on other compositors the value is saved but the compositor is not changed.
- **Opacity**: adjusts in 5% steps between 20% and 100%.

While the panel is open, terminal contents are hidden and the menu is the only thing drawn inside the window. The panel background uses the active theme background with the same opacity and blur as the terminal, following changes immediately. Blur intensity is reloaded in KWin with `org.kde.kwin.Effects.reconfigureEffect blur`. Changes are applied live and saved to `config.json` and to the active theme file (`opacity`, `blur` and `blur_strength`), so a theme can control its own appearance. `Esc` or `Enter` closes the panel. If a theme defines `opacity`/`blur`/`blur_strength`, those values take priority over `window.opacity`/`window.blur`/`window.blur_strength` in `config.json`.

### Theme gallery

Each image is an offscreen GPU sample rendered by Kyot with the theme's own palette, ANSI colors, text styles, 24-bit truecolor and the KGP demo image. These samples demonstrate colors and image rendering, not window decorations or the tab bar. **[Open Themes for downloads and community submissions →](THEMES.md)**

| Classic | Dracula |
| --- | --- |
| <img src="docs/themes/classic.png" alt="Classic theme" width="410"> | <img src="docs/themes/dracula.png" alt="Dracula theme" width="410"> |
| **Tokyo Night** | **Catppuccin Mocha** |
| <img src="docs/themes/tokyo-night.png" alt="Tokyo Night theme" width="410"> | <img src="docs/themes/catppuccin-mocha.png" alt="Catppuccin Mocha theme" width="410"> |
| **Catppuccin Latte** | **Gruvbox Dark** |
| <img src="docs/themes/catppuccin-latte.png" alt="Catppuccin Latte theme" width="410"> | <img src="docs/themes/gruvbox-dark.png" alt="Gruvbox Dark theme" width="410"> |
| **Nord** | **One Dark** |
| <img src="docs/themes/nord.png" alt="Nord theme" width="410"> | <img src="docs/themes/one-dark.png" alt="One Dark theme" width="410"> |
| **Solarized Dark** | **Solarized Light** |
| <img src="docs/themes/solarized-dark.png" alt="Solarized Dark theme" width="410"> | <img src="docs/themes/solarized-light.png" alt="Solarized Light theme" width="410"> |
| **Monokai** | |
| <img src="docs/themes/monokai.png" alt="Monokai theme" width="410"> | |

### Configuration and theme files

On first launch Kyot creates `config.json` and the `themes/` directory in:

```text
~/.config/kyot/
├── config.json
└── themes/
    ├── classic.json
    ├── dracula.json
    ├── tokyo-night.json
    ├── catppuccin-mocha.json
    ├── catppuccin-latte.json
    ├── gruvbox-dark.json
    ├── nord.json
    ├── one-dark.json
    ├── solarized-dark.json
    ├── solarized-light.json
    └── monokai.json
```

If `XDG_CONFIG_HOME` is set, `$XDG_CONFIG_HOME/kyot` is used. Run `kyot --config-dir` to print the active path. Files are watched and reloaded while Kyot is running.

Example `config.json` (omitted options keep their defaults):

```json
{
  "theme": "classic",
  "shell": null,
  "scrollback": 10000,
  "font": {
    "family": "monospace",
    "size": 12.0,
    "line_height": 1.0,
    "bold_as_bright": true,
    "auto_fit": true,
    "min_size": 6.0,
    "fit_columns": 80,
    "fit_rows": 18
  },
  "window": {
    "opacity": 0.85,
    "blur": true,
    "blur_strength": 1.0,
    "padding": 10,
    "columns": 110,
    "rows": 30,
    "decorations": true
  },
  "cursor": {
    "style": "block"
  },
  "keybindings": {
    "font_increase": "ctrl+equal",
    "font_decrease": "ctrl+-",
    "font_reset": "ctrl+0",
    "split_vertical": "ctrl+shift+f",
    "split_horizontal": "ctrl+shift+g",
    "close_pane": "ctrl+shift+w",
    "focus_left": "ctrl+shift+left",
    "focus_right": "ctrl+shift+right",
    "focus_up": "ctrl+shift+up",
    "focus_down": "ctrl+shift+down",
    "resize_left": "ctrl+alt+left",
    "resize_right": "ctrl+alt+right",
    "resize_up": "ctrl+alt+up",
    "resize_down": "ctrl+alt+down",
    "copy": "ctrl+shift+c",
    "paste": "ctrl+shift+v",
    "appearance": "ctrl+shift+p",
    "new_tab": "ctrl+shift+t",
    "close_tab": "ctrl+shift+q",
    "next_tab": "ctrl+pagedown",
    "previous_tab": "ctrl+pageup"
  },
  "setup_done": true
}
```

Cursor styles are `block`, `beam` and `underline`. `shell` can be set to an explicit executable path; `null` uses `$SHELL` or `/bin/sh`. `scrollback` is the maximum number of saved lines per pane. `setup_done` records whether the default-terminal prompt was answered; setting it back to `false` makes Kyot ask again on the next interactive launch.

### Theme packs

A theme pack is a folder containing Kyot JSON themes. Extract ZIP/TAR files before installing; Kyot does not import other terminal emulators' formats automatically.

```text
~/.config/kyot/themes/
└── my-pack/
    ├── carbon-dark.json
    └── ocean-dark.json
```

To activate `carbon-dark`, change only the `theme` option in `config.json`:

```json
"theme": "my-pack/carbon-dark"
```

Use the relative path inside `themes/` without `.json`. For a file directly in the folder, such as `classic.json`, use `"theme": "classic"`. Kyot also accepts the name with `.json` and avoids duplicating the extension. Changes reload automatically.

A minimal theme:

```json
{
  "name": "carbon-dark",
  "background": "#080808",
  "foreground": "#d0d0d0",
  "cursor": "#d0d0d0",
  "opacity": 0.85,
  "blur": true,
  "blur_strength": 0.8
}
```

`opacity`, `blur` and `blur_strength` are optional. When present they belong to the theme and override `window.opacity`/`window.blur`/`window.blur_strength`. Omitted colors fall back to the `classic` theme. For the full ANSI palette, use `normal` and `bright` arrays with 8 hexadecimal colors each. Copying `classic.json` and editing the copy preserves every field. Built-in theme names and identifiers are in English.

## Images and KGP 1.3

**KGP** is Kyot's native image protocol. A program sends control sequences containing the image in Base64; the terminal decodes RGBA pixels and draws them as GPU textures together with terminal content. It does not simulate images with colored characters and does not require receiving a file path through the protocol.

In practice, run `kyot img picture.png` **inside Kyot** to display an image beside your shell output, or `kyot img --demo` to try it. The image travels through the terminal's output stream; Kyot renders it, reserves space and keeps the following prompt below it. The sending program and terminal must both understand KGP.

**KGP is not Kitty's graphics protocol**, Sixel or iTerm2's image protocol. Existing tools do not gain image support automatically: use `kyot img` or implement a KGP adapter. It does not execute the image as a program, and supported GIF files are shown as a static image, not an animation.

KGP revision **1.3** covers inline placements at the cursor row, pixel/cell/percentage sizing, aspect-preserving `contain` or stretching `stretch`, horizontal centering, automatic row reservation with cursor advancement, resize/reflow tracking, validation limits and a bounded decoded-image cache with explicit clearing. The APC frame prefix remains `KGP1` (major version 1).

### Daily use

Run these commands **inside Kyot**:

```bash
kyot img --demo
kyot img photo.png -w 25% --center
kyot img photo.jpg -w 400px
kyot img photo.webp -w 30c
kyot img photo.png -w 400px -h 300px --fit contain
kyot img photo.png -w 400px -h 300px --fit stretch
kyot img photo.png --fullscreen
kyot img --clear
kyot img --help
```

| Option | Meaning |
| --- | --- |
| `-w`, `--width` | Width in pixels (`400px`), cells (`30c`) or percentage (`50%`) |
| `-h`, `--height` | Height in the same units; without height, aspect ratio is preserved |
| `--center` | Horizontally centers the image |
| `--fit contain` | Preserves aspect ratio inside the requested dimensions (default) |
| `--fit stretch` | Uses the requested width and height, allowing distortion |
| `--fullscreen` | Fits the image within the available area, leaving space for the cursor line; does not change window mode |
| `--responsive` | Accepted for compatibility; fitting to the available area is already active |
| `--demo` | Shows a built-in demonstration image |
| `--clear` | Removes KGP images from the active screen |

Supported formats include PNG, JPEG, WebP, BMP and static GIF (decoded through the Rust `image` crate). The image is constrained to the available area; percentages track the terminal area size. In other terminals KGP sequences may be ignored.

Kyot does not install Fastfetch shell hooks or alter `.bashrc`. Tools without KGP support need an explicit adapter to display images; `kyot img` is the built-in integration point.

### Protocol for developers

Every command is wrapped by **APC** (`ESC _`) and **ST** (`ESC \`), with no spaces:

```text
ESC _ KGP1;begin;width;width_unit;height;height_unit;center;fit ESC \
ESC _ KGP1;data;BASE64 ESC \
ESC _ KGP1;end ESC \
ESC _ KGP1;clear ESC \
```

- Units: `0` = pixels, `1` = cells, `2` = percentage.
- Dimension `0` means automatic in the protocol; the CLI expects non-zero dimensions when specified.
- Center: `0` = off, `1` = horizontal centering.
- Fit: `0` = contain, `1` = stretch.
- Send the file contents in Base64 in chunks of up to **4096 characters** between `begin` and `end`.
- The CLI limits each file to **24 MiB**. The receiver limits Base64 transfer to **32 MiB**, the decoded-image cache to **768 MiB per pane**, and each image to **4096 × 4096 pixels** with a single decode allocation capped at **128 MiB**.
- The protocol does not read files by path and does not send an acknowledgement in this revision.

Python example, to run inside Kyot:

```python
import base64
import sys
from pathlib import Path

def send(command):
    sys.stdout.write(f"\x1b_KGP1;{command}\x1b\\")

data = base64.b64encode(Path("photo.png").read_bytes()).decode("ascii")
send("begin;50;2;0;0;1;0")  # 50% width, automatic height, centered
for offset in range(0, len(data), 4096):
    send("data;" + data[offset:offset + 4096])
send("end")
sys.stdout.flush()
```

## Build from source

Install stable Rust from [rustup](https://rustup.rs/) and the Debian build dependencies:

```bash
sudo apt install build-essential pkg-config libxkbcommon-dev \
  libwayland-dev libudev-dev libfreetype6-dev dpkg-dev python3
cargo test --release --locked
cargo build --release --locked
./target/release/kyot --version
```

The [CI workflow](docs/CI.md) builds distribution-labelled packages and archives for Releases.

Run the GPU and native Wayland tests from a live Wayland session with a graphics adapter and system fonts (they are ignored by default):

```bash
cargo test --release --locked -- --ignored --test-threads=1
```

An opt-in GUI test opens a temporary **native Wayland** window and checks independent shells, inherited folders, tab switching, splits, closing tabs and hidden shell exits. It uses no compositor-specific input injection and deliberately removes `DISPLAY`, so it cannot silently use Xwayland. Run it from a live Wayland session:

```bash
python3 scripts/test-wayland.py
```

To regenerate the gallery from the current binary without editing personal settings:

```bash
python3 scripts/theme-gallery.py
```

## Source, contributions and backups

The public repository is [kitsuioky/kyot](https://github.com/kitsuioky/kyot). Theme submissions have a dedicated [Themes page](THEMES.md) and issue form. The published repository starts with the current source, not the internal beta history.

```bash
git clone https://github.com/kitsuioky/kyot.git
cd kyot
git status
git log --oneline --decorate
```

To keep a copy of the history on another disk:

```bash
git bundle create /path/to/backup/kyot.bundle --all
```

The bundle only includes what was committed. Local Git does not protect against disk loss: keep the backup on another device. Binaries and packages in `target/` and `dist/` are not stored in history.

## Release scope and limitations

Kyot does not provide GIF animation, `cover` scaling or per-image opacity. KGP is the only image protocol included; images are transferred inside the terminal stream and decoded by Kyot. It is not a claim of universal terminal-emulation or Kitty image compatibility. Text reflow, full-screen application isolation, tab lifecycle and KGP space reservation have regression tests; behavior can still vary with shells, applications, fonts and window systems. Explicit newlines sent by programs are not removed by reflow.

This version targets Linux Wayland sessions; there is no native Windows or X11 window backend.

## License

Kyot is open-source software under the [MIT license](LICENSE), copyright © 2026 kytsu. Third-party dependencies retain their respective licenses.
