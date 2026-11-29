---
name: console
description: Rules for the Synevyr console, the UI the desktop app shows in its window. Load before designing, mocking up or editing anything under console/, choosing colors, or producing a palette or UI artifact. Covers the palette approval gate, the banned visual treatments, tokens, components, loading states and layout rules.
---

# Console

## Stack

SolidJS and TypeScript in strict mode, built with Vite into `console/dist`, which the desktop app (`crates/app`) embeds when it compiles. Prettier formats, ESLint with `eslint-plugin-solid` lints, and `tsc --noEmit` type-checks; `cargo xtask check` runs all three.

## The palette

The user approved **B. Routing Teal** on 2026-11-25. `Documentation/agent/design/palette.md` holds every token and its use; `console/src/styles/tokens.css` is built from that page and is the only file that holds a color.

- Teal `#14B8A6` is the primary: buttons, the active page, the active tab. Text on teal is dark.
- Links stay Carpathian's brand blue, so a link never reads as a button.
- Pink is attention only. Success and error keep Carpathian's colors.
- Teal sits near the success green, so a state is never shown by hue alone: a status pill always carries its word.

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
- `cargo xtask check` runs Prettier's check, ESLint, `tsc --noEmit` and the Vitest tests, then writes the bundle. `cargo xtask console` writes the bundle alone. Never run npm by hand.
- Copy follows the user's shipped product voice: short functional leads, Title Case card headings, "No X yet" empty states, and errors that say what could not be done. Pluralize with `plural` and show times with `duration` from `src/text.ts`.

## Keywords

console, UI, frontend, SolidJS, Solid, TypeScript, Vite, Prettier, ESLint, palette, Routing Teal, teal, palette approval, colors, tokens, tokens.css, no purple, no emojis, no glassmorphism, no gradients, artifact, design, Carpathian palette, components, component index, modal, dialog, spinners, skeleton, placeholder, flicker, cards, tabs, detail page, eyebrow labels
