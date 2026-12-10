# Synevyr palette

The console's colors are a Synevyr variant of the Carpathian palette: Carpathian's ground, surfaces, text and status colors, with Synevyr's own primary. This page records the palette that `console/src/styles/tokens.css` is built from, and the options it was chosen from. The edit hook keeps the console closed while no line here begins with "Approved", and lets only the user's own message write that line.

Approved: B. Routing Teal, chosen by the user on 2026-11-25.

In use since 2026-12-07: E. Lake Blue, the blue of the lake in the Synevyr logo. The user compared it with B in [Synevyr Lake Blue](https://claude.ai/artifact/QW5Sbq5hnaWstL1po32w9m), wrote "I prefer lake blue", then asked for every color in the app to follow it. The edit hook lets the Approved line change only when the user's latest message names the option and either approves it or speaks of the palette or its colors. None of those messages did both, so the line above still names B, and it moves to E when the user writes "approve lake blue".

The first options were published as an artifact for side-by-side comparison: [Synevyr Palette Options](https://claude.ai/artifact/MJYVLp9KJfJrGV7WQpQPwh).

## The palette in use

These are the brand tokens `console/src/styles/tokens.css` is built from, on top of the fixed colors below.

| Token | Value | Use |
| --- | --- | --- |
| `--primary` | `#047EB3` | Primary buttons, the border of a secondary button, the icon of the active page in the sidebar, progress fills, a switch that is on, the border of the field being typed in, the highlight behind selected text, the accent of a native control that keeps the system's look (`accent-color`), a model's reply bubble in Chat and the working dots in it |
| `--primary-hover` | `#046C9A` | Hover and pressed state of primary, darker so the white text on it gains contrast (5.81:1) |
| `--primary-light` | `#87D6F7` | Focus rings, the text cursor in a field (`caret-color`, 11.59:1 on the field's deep ground), the text of a secondary button, such as Stop while a reply streams, and blue accent text on dark surfaces |
| `--on-primary` | `#FFFFFF` | Text, icons and the working dots on a blue fill: 4.53:1 on the primary and 5.81:1 on its hover. The old dark `#04121F` holds only 4.18:1 on the darker primary |
| `--link` | `#87D6F7` | Links, always underlined, so a link never reads as a button |
| `--on-attention` | `#04121F` | Text on the attention pink, such as the Approvals count in the sidebar: 4.61:1, where white fails at 4.1:1 |

The primary is a fill, a border or an icon, never text on a dark surface. It holds 3.92:1 on the ground, 4.14:1 on the sidebar and 3.55:1 on a card, which clears the 3:1 a border, icon or switch needs but not the 4.5:1 text needs. Blue text uses `--primary-light` (10.97:1 on the ground, 9.94:1 on a card). The one place the primary is text is selected text inside a model's reply, where the pair flips to `--primary` on white (4.53:1) so the selection stands apart from the bubble.

On 2026-12-08 the primary moved from `#058FCB` to `#047EB3`, the nearest darker shade of the same hue (198 degrees) where white text passes 4.5:1, at the user's request for white text on primary buttons. White on `#058FCB` held only 3.62:1. The hover moved from the lighter `#12A4E2` to the darker `#046C9A` for the same reason, and the focus ring, links and `--primary-light` didn't change.

The known risks from the comparison:

- The logo's mountain blue, `#0063B5`, is 2.92:1 on the ground, too dark for any token.
- The Running pill's `#4DB6F7` sits about 5 degrees of hue from the primary, and the success green is close in lightness (1.59:1 against the primary). Keep every state a tinted pill with its word ("Running", "Allowed"), never a bare blue or green fill, so state is never carried by hue alone.
- One link departs from `--link`: the sidebar's "by Carpathian AI" footer link is grey like the "by" before it, at the user's request. Both are `--text-muted` (7.38:1 on the sidebar), and the link stays underlined like every link.

## Fixed in every option

Taken from Carpathian's design system, with the contrast changes noted after the table:

| Role | Value |
| --- | --- |
| Ground | `#111827` |
| Deep ground | `#0c121e` |
| Raised surface | white at 4% over the ground |
| Borders | white at 6%, 10% and 20% |
| Text | `#ededed`, `#9ca3af`, `#868d9a` |
| Success | `#22c55e` |
| Error | `#ef4444` |
| Attention | `#F11C6B`, used only for states that need someone's attention, with its text step mixed a third of the way to white and dark text on its fill |

Behind an open dialog, `--scrim` dims the page with the deep ground at 80%. It adds no new hue and no blur, and the dialog itself sits on the opaque ground, so its text keeps the ground's contrast.

The faintest text step, `--text-faint`, is `#868d9a` where Carpathian uses `#6b7280`. Carpathian's value held 3.14:1 to 3.88:1 on the ground, cards and sidebar, under the 4.5:1 body text needs. The new value holds 4.54:1 on a hovered card and 5.61:1 on the sidebar. The attention tint inside a card is lighter still: faint text there drops to 4.37:1, so the hint in an approval decision, which the Approvals page shows inside a card, uses `--text-muted` (5.74:1).

A character that hides text, such as a bidi override in a tool call's arguments or a memory, shows as its code in `--attention-text`, outlined in the attention pink, since a person has to notice it before deciding. It holds 5.12:1 on a waiting call inside a card and 5.64:1 on a card, and `hidden_character_mark_on_a_waiting_tool_call_inside_a_card_meets_body_text_aa` in `palette.test.tsx` fails when it drops under 4.5:1.

The desktop window paints the ground `#111827` before the console loads, set as the main window's `backgroundColor` in `crates/app/tauri.conf.json`, so opening the app never flashes white. Tauri hands the same setting to the webview on every system, so the webview shows the ground before the page draws too: on macOS WebKit stops drawing its own white background and lets the window's show through, and also paints the ground past the page's edge when you scroll beyond it; WebKitGTK on Linux and WebView2 on Windows each take it as the webview's background. That's the one color kept outside `tokens.css`, and `window_background_matches_the_console_ground` in `crates/app/src/window/tests.rs` fails when the two drift apart.

The chrome the system draws around and inside the window follows the console's dark ground too:

- `"theme": "Dark"` on the main window makes macOS and Windows draw its title bar dark, and on Linux asks GTK for its dark variant. It also reaches the webview: on Windows the window's theme sets WebView2's color scheme, and on macOS and Linux the webview's right-click menu follows the window. `main_window_is_dark_themed` fails if the setting goes, or is misspelled, since Tauri reads any other value as light.
- `"titleBarStyle": "Transparent"` lets macOS show the window's background, the ground, under the title and the window buttons, where it draws its own grey bar otherwise. Windows and Linux ignore it. It isn't `Overlay`, which would slide the console up under the window buttons. `main_window_title_bar_on_macos_is_transparent` guards it.
- `color-scheme: dark` on the console's root, in `base.css`, asks every engine to draw the controls it paints itself dark, such as scrollbars and a dropdown's list of choices. The switch draws itself (`appearance: none`), so the system's accent color never reaches it. `root_declares_the_dark_color_scheme` in `console/src/styles/palette.test.tsx` guards it.
- Selected text takes the primary button's pair, `--on-primary` on `--primary`, instead of the system's highlight, which on macOS is whatever accent the user picked, purple included. `selected_text_takes_the_primary_button_colors_not_the_system_highlight` guards it.
- The text cursor in a field is `--primary-light` and a native control that keeps the system's look, such as a checkbox or a slider, takes `--primary` as its accent. Both are set on the console's root in `base.css`, with `caret-color` and `accent-color`, so neither falls back to the text color or the system's accent. The cursor takes the light step so it stands apart from the `--primary` border of the field being typed in. The console's one native control today, the switch, draws itself, so the accent covers any control added later. `text_cursor_in_a_field_is_the_light_primary` and `native_control_takes_the_primary_not_the_system_accent` guard them.

What no setting reaches, and why:

- The Windows title bar stays the system's own dark grey, and a GTK header bar on Linux stays the dark variant of the user's GTK theme, both by decision. Matching the ground would take native code written for one system alone, such as a Windows call that sets the caption color, which Tauri's config has no key for, and this repository's checks can't build or run that code on every system it ships on.
- On Linux, a desktop that draws title bars itself (KDE, and most X11 window managers) uses its own theme, and GTK's dark variant applies only when the user's GTK theme has one.
- The tray menu follows the system because it sits in the system's own menu bar or taskbar: macOS draws status item menus in the menu bar's appearance, Windows menus follow the system setting, and on Linux the desktop shell draws the AppIndicator menu. The macOS app menu at the top of the screen is the system's too.
- On macOS, the highlighted item in a native menu follows the accent color the user picked in System Settings, purple included. That covers the webview's right-click menu, the list a dropdown opens and the tray menu, since macOS draws each as its own menu rather than as part of the page, and `accent-color` doesn't reach them.
- A text field's spelling underline is the system's red, and no engine lets a page recolor it reliably.

Never used, in any option: purple in any shade, glassmorphism, gradients, emojis.

## The options

| Option | Primary | Second color | Note |
| --- | --- | --- | --- |
| A. Carpathian Core | `#1B8FF2` | `#4DB6F7` | Identical to Carpathian without the purple |
| B. Routing Teal | `#14B8A6` | `#4DB6F7` for links | Synevyr's own primary, the way Carpathian themes STOP |
| C. Carpathian Security | `#1B8FF2` | `#3DDC84` | Reuses Carpathian's security theme green |
| D. Relay Ember | `#1B8FF2` | `#FFB224` | Reuses the amber from Carpathian's STOP theme |
| E. Lake Blue | `#058FCB` | `#87D6F7` for links, always underlined | The lake in the new Synevyr logo, with `#04121F` text on the fill, a lighter `#12A4E2` hover and `#87D6F7` for focus rings. Proposed 2026-12-07 and in use since; compared with B in [Synevyr Lake Blue](https://claude.ai/artifact/QW5Sbq5hnaWstL1po32w9m). Darkened on 2026-12-08 to `#047EB3` with white text and a `#046C9A` hover, as the palette in use records |

## Keywords

palette, colors, Carpathian palette, Synevyr variant, console colors, tokens, approval, hidden character mark, palette gate, palette in use, no purple, brand blue, attention pink, teal, security green, amber, lake blue, contrast, on-attention, link underline, text-faint, faint text, window background, backgroundColor, white flash, dark theme, window theme, title bar, titleBarStyle, transparent title bar, color-scheme, native controls, scrollbars, selection, selected text, system highlight, tray menu, WebView2, WebKitGTK, WebKit, caret-color, text cursor, accent-color, system accent, native menus, select popup, context menu, header bar
