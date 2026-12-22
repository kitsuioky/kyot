# Kyot on Wayland

Kyot supports both **Wayland and X11**. This page covers the Wayland-specific
integrations, none of which is a mandatory compositor dependency.
Use `KYOT_WINDOW_BACKEND=wayland kyot` to force native Wayland, or
`KYOT_WINDOW_BACKEND=x11 kyot` for X11. Automatic selection uses the session.

## Shared behavior

- **App ID:** `kyot`, matching `kyot.desktop`. Use it for launcher grouping and window rules.
- **Shell independence:** tabs and splits are internal to Kyot, not bound to compositor workspaces.
- **Graphics:** Vulkan and OpenGL adapters are considered automatically. To isolate a driver issue, try `KYOT_GPU_BACKEND=gl kyot` or `KYOT_GPU_BACKEND=vulkan kyot`.
- **Decorations:** the build includes a client-side fallback for compositors that do not supply server-side title bars, notably GNOME.
- **Scaling and tiling:** handled through winit's native Wayland backend; no Hyprland/Niri/KWin IPC is required for resizing.
- **Clipboard:** install `wl-clipboard`. Primary-selection support varies by compositor.
- **Transparency:** configure `window.opacity` or theme opacity. A compositor-level opacity rule can multiply this opacity, so avoid applying both unintentionally.
- **Blur:** the in-app blur request is KWin-specific. Other compositors can supply blur through their own rules; Kyot does not edit those rules automatically.

## Hyprland

Launch `kyot` from your application launcher, or add a binding to your existing Hyprland configuration:

```ini
bind = SUPER, Return, exec, kyot
```

Window rules identify the Wayland app as `kyot`. Hyprland blur is compositor-controlled: use the blur/window-rule syntax appropriate to your installed Hyprland version. Kyot does not install global Hyprland effects or remap workspaces.

## Niri

An optional binding in your existing `config.kdl`:

```kdl
binds {
    Mod+Return { spawn "kyot"; }
}
```

Merge the binding into the existing `binds` block rather than replacing your configuration. Niri sees app ID `kyot`. Normal window operation and transparency do not require workspace IPC; blur availability depends on the installed compositor/version, not on the Kyot blur toggle.

## Noctalia and Umbriel

**Noctalia is a desktop shell**. Kyot connects to the compositor underneath it—such as Hyprland, Niri or Umbriel—rather than to Noctalia itself. Launchers can discover the installed `kyot.desktop` entry. No Noctalia plugin is required.

**Umbriel is a Wayland compositor**, usable with or without Noctalia. If your Umbriel version supports these documented window-rule keys, an optional compositor-controlled blur rule is:

```toml
[[window_rule]]
match.app_id = "^kyot$"
blur = true
blur_client_requests = false
```

Merge it into your own configuration and keep the compositor's master blur option enabled. Kyot does not implement Umbriel's `ext_background_effect_v1` client protocol; this rule delegates the effect to Umbriel itself. See [Umbriel appearance rules](https://github.com/noctalia-dev/umbriel/blob/main/docs/user/window-rules-appearance.md).

## GNOME, KDE Plasma, XFCE and Cinnamon

For the Wayland-specific behavior below, use a Wayland session. X11 sessions
are also supported through the separate X11 backend.

- **KDE Plasma:** native Wayland lifecycle tested locally. The first-run opt-in sets Dolphin/KIO terminal preferences. Blur is optional; global strength adjustment requires `KYOT_KWIN_GLOBAL_BLUR=1`.
- **GNOME:** client-side decorations are available. The opt-in uses supported terminal GSettings preferences and xdg-terminal-exec. Nautilus actions from third-party extensions may ignore those preferences.
- **XFCE:** Wayland or X11. The helper entry and `xfce4/helpers.rc` preference support Thunar/Preferred Applications.
- **Cinnamon:** Wayland or X11. The opt-in supports its terminal GSettings schema.

The first-run question changes preferences only after consent. These integrations do not install or switch desktop sessions.

## Validation status

KDE Plasma Wayland has been exercised locally with real PTYs, tab lifecycle and GPU rendering. Hyprland, Noctalia, Niri, Umbriel, GNOME, XFCE Wayland and Cinnamon Wayland are compatibility targets, **not locally certified environments**. Please include compositor/version, graphics driver and steps when reporting an issue.

```bash
python3 scripts/test-wayland.py
KYOT_GPU_BACKEND=gl python3 scripts/test-wayland.py
```

The test uses a temporary Kyot configuration with blur disabled; it does not change personal themes or compositor settings. A native Wayland connection and working graphics driver are required. Build dependencies remain separate from desktop compatibility; the Debian 13 binary may need rebuilding for older distributions.
