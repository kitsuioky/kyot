# Themes

**Find your colors. Share your setup.**

Kyot ships with eleven palettes. Download a JSON file below, or share your own
with the community.

## Gallery

| Theme | Preview | Download |
| --- | --- | --- |
| Classic | <img src="docs/themes/classic.png" width="300" alt="Classic"> | [JSON](themes/builtin/classic.json) |
| Dracula | <img src="docs/themes/dracula.png" width="300" alt="Dracula"> | [JSON](themes/builtin/dracula.json) |
| Tokyo Night | <img src="docs/themes/tokyo-night.png" width="300" alt="Tokyo Night"> | [JSON](themes/builtin/tokyo-night.json) |
| Catppuccin Mocha | <img src="docs/themes/catppuccin-mocha.png" width="300" alt="Catppuccin Mocha"> | [JSON](themes/builtin/catppuccin-mocha.json) |
| Catppuccin Latte | <img src="docs/themes/catppuccin-latte.png" width="300" alt="Catppuccin Latte"> | [JSON](themes/builtin/catppuccin-latte.json) |
| Gruvbox Dark | <img src="docs/themes/gruvbox-dark.png" width="300" alt="Gruvbox Dark"> | [JSON](themes/builtin/gruvbox-dark.json) |
| Nord | <img src="docs/themes/nord.png" width="300" alt="Nord"> | [JSON](themes/builtin/nord.json) |
| One Dark | <img src="docs/themes/one-dark.png" width="300" alt="One Dark"> | [JSON](themes/builtin/one-dark.json) |
| Solarized Dark | <img src="docs/themes/solarized-dark.png" width="300" alt="Solarized Dark"> | [JSON](themes/builtin/solarized-dark.json) |
| Solarized Light | <img src="docs/themes/solarized-light.png" width="300" alt="Solarized Light"> | [JSON](themes/builtin/solarized-light.json) |
| Monokai | <img src="docs/themes/monokai.png" width="300" alt="Monokai"> | [JSON](themes/builtin/monokai.json) |

## Install a theme

1. Open the JSON download and use GitHub's **Download raw file** action.
2. Put the file in `~/.config/kyot/themes/` (or `$XDG_CONFIG_HOME/kyot/themes/`).
3. Open Kyot's appearance panel with **Ctrl+Shift+P** and select the theme.

You can also set `"theme": "theme-name"` in `config.json`. Changes reload live.
Use a new filename for custom variations instead of overwriting a personal theme.

For a pack, put its folder under `themes/` and select the relative name, such as
`my-pack/midnight-garden`.

## Share a theme

[Submit a theme](https://github.com/kitsuioky/kyot/issues/new?template=theme.yml)
with the JSON and a screenshot, or open a pull request:

1. Add `themes/community/your-theme.json`, with a lowercase filename.
2. Include both eight-color ANSI arrays and the background, foreground, cursor
   and selection colors. Use the builtin files as examples.
3. Add a screenshot and gallery link, crediting the author.
4. Run `python3 scripts/check-themes.py`.

Themes are data, not executable scripts. Share only files and images you have
permission to distribute under the project's MIT license. Community submissions
are reviewed before appearing in the gallery.

The community gallery starts empty—no fictional authors or submissions.
[Browse submitted themes](https://github.com/kitsuioky/kyot/issues?q=is%3Aissue+label%3Atheme).
See [the contribution guide](CONTRIBUTING.md) and [full theme documentation](REFERENCE.md#theme-packs).
