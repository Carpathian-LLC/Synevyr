---
name: console
description: Rules for the Synevyr console, the UI the desktop app shows in its window. Load before designing, mocking up or editing anything under console/, choosing colors, or producing a palette or UI artifact. Covers the palette approval gate, the banned visual treatments, tokens, components, loading states and layout rules.
---

# Console

## Stack

SolidJS and TypeScript in strict mode, built with Vite into `console/dist`, which the desktop app (`crates/app`) embeds when it compiles. Prettier formats, ESLint with `eslint-plugin-solid` lints, and `tsc --noEmit` type-checks; `cargo xtask check` runs all three.

## The palette

The console uses **E. Lake Blue**, the blue of the lake in the Synevyr logo, which the user chose on 2026-12-07 over B. Routing Teal. `Documentation/agent/design/palette.md` holds every token and its use; `console/src/styles/tokens.css` is built from that page and is the only file that holds a color, apart from the desktop window's `backgroundColor` in `crates/app/tauri.conf.json`, which stays `--ground` so the window never flashes white. A test in `crates/app/src/window/tests.rs` fails when they differ. The page's `Approved:` line still names B until the user approves E in a message the edit hook accepts, and the page says why.

- Lake blue `#047EB3` is the primary: buttons, the active page's icon, progress fills, a switch that is on, the field being typed in, the highlight behind selected text and the accent of any native control that keeps the system's look (`accent-color` on the root in `base.css`). Text on it is white, at the user's request, and passes 4.5:1. Its hover `#046C9A` is darker, so the hovered button keeps the contrast. `palette.test.tsx` guards both.
- The chrome around the console stays dark on a light system: `color-scheme: dark` on the root in `base.css` darkens native scrollbars and dropdown lists, and the main window in `tauri.conf.json` keeps `"theme": "Dark"` and a `"Transparent"` macOS title bar. Its `backgroundColor` reaches the webview on all three systems, WebKit on macOS, WebKitGTK on Linux and WebView2 on Windows. `palette.md` lists what no setting reaches and why: the Windows title bar and the Linux header bar stay the system's dark by decision, the tray menu follows the system, and on macOS the highlighted item in a native menu follows the system's accent. Tests in `palette.test.tsx` and `window/tests.rs` guard each setting.
- Text on a card uses `--primary-light`, never `--primary`, which drops below 4.5:1 on a raised surface.
- Links are `#87D6F7` and always underlined, so a link never reads as a button. The one link in another color is the sidebar's "by Carpathian AI" footer link, grey like the "by" before it at the user's request, and underlined all the same.
- Pink is attention only, with dark text on its fill. Success and error keep Carpathian's colors.
- The Running blue sits near the primary, so a state is never shown by hue alone: a status pill always carries its word.
- The focus ring is `--primary-light`, set by `:root :focus-visible`, one step above a single class, since buttons, sidebar items, tabs and clickable rows and stats reset with `all: unset`, which at the same weight would wipe the ring. The text cursor in a field is `--primary-light` too, set by `caret-color` on the root, so it stands apart from the field's `--primary` border.
- `console/src/styles/palette.test.tsx` loads both stylesheets and fails when the footer link loses its underline or its grey, when a focused button or sidebar item loses its ring, when the text cursor or a native control's accent leaves the primary family, when a secondary button looks like the default or the primary one, or when the footer, the Approvals count, a primary button, a secondary button inside a card, faint text on a hovered card or an approval decision's hint inside a card drops under 4.5:1. Its contrast helper blends every translucent layer behind the text, so a test of a nested surface measures what the eye sees. `--text-faint` is `#868D9A`, lighter than Carpathian's `#6B7280`, which failed that bar; it still fails on a tint inside a card, so text there uses `--text-muted`. Check a new text pair the same way.

The edit hook keeps `console/` closed whenever `palette.md` has no `Approved:` line, and only the user's own message can write that line. A new palette goes back through an artifact for the user to compare.

## Banned outright

- Purple in any shade, any form: hex, rgb, hsl, oklch, a color keyword such as `rebeccapurple`, or a utility class. The write hook checks the hue of every color literal and refuses the purple keywords.
- Emojis.
- Glassmorphism: no backdrop blur, frost or translucent glass surfaces.
- Gradients.

## Tokens

- No color, alpha, blur, radius or spacing literal outside `console/src/styles/tokens.css`. Everything else names a token.

## Components

- Never hand-roll a modal, card, panel or dialog: add the shape to the component library, then use it. When you touch a screen that hand-rolls one, migrate it and delete the markup it replaces.
- The console component index lists every shape in the library. Search it before building, and add to it in the same change.
- No eyebrow labels above headings, and no accent rails along the edge of a card.

## Loading and data

- No spinners. Hold data as empty while a request is in flight and render nothing until it arrives.
- A placeholder, when one is needed, keeps the shape of the card it stands in for and never moves. A skeleton is allowed only if it can't flicker. Nothing in the console may flicker.

## Layout

- Data lists are cards, never tables.
- A resource with several management surfaces gets one detail page with tabs, never several modal buttons.

## Code

- No comments, no console calls and no eslint-disable in frontend code.
- Every check runs in the daemon. The console may check input to help the user, never as the only check.
- `cargo xtask check` runs Prettier's check, ESLint, `tsc --noEmit` and the Vitest tests, then writes the bundle. `cargo xtask console` writes the bundle alone. `cargo tauri dev` from `crates/app` serves the screens through `cargo xtask console --dev` and reloads them on save, so the user can watch a change land. Never run npm by hand.
- Copy follows the user's shipped product voice: short functional leads, Title Case card headings, "No X yet" empty states, and errors that say what could not be done. Pluralize with `plural` and show times with `duration` from `src/text.ts`.
- Copy is plain, everyday words. A page lead is one short sentence, such as "Work that's waiting for your OK." The user rejects lines that read as machine-written:
  - a list after a colon;
  - paired clauses that mirror each other, such as "General chats share one, and each playbook keeps its own";
  - inside words such as grade, controller or entitlement.

## Keywords

console, UI, frontend, SolidJS, Solid, TypeScript, Vite, Prettier, ESLint, palette, Lake Blue, lake blue, Routing Teal, palette approval, contrast, contrast test, link underline, text-faint, window background, dark theme, title bar, color-scheme, selection, focus ring, focus-visible, all unset, caret-color, text cursor, accent-color, system accent, native menus, native chrome, colors, tokens, tokens.css, no purple, no emojis, no glassmorphism, no gradients, artifact, design, Carpathian palette, components, component index, modal, dialog, spinners, skeleton, placeholder, flicker, cards, tabs, detail page, eyebrow labels
