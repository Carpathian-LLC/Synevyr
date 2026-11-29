# Synevyr palette

The console's colors are a Synevyr variant of the Carpathian palette: Carpathian's ground, surfaces, text and status colors, with teal as Synevyr's own primary. This page records the approved palette that `console/src/styles/tokens.css` is built from, and the options it was chosen from. The edit hook keeps the console closed while no line here begins with "Approved", and lets only the user's own message write that line.

Approved: B. Routing Teal, chosen by the user on 2026-11-25.

The options were published as an artifact for side-by-side comparison: [Synevyr Palette Options](https://claude.ai/artifact/MJYVLp9KJfJrGV7WQpQPwh).

## Approved palette

These are the brand tokens `console/src/styles/tokens.css` is built from, on top of the fixed colors below.

| Token | Value | Use |
| --- | --- | --- |
| `--primary` | `#14B8A6` | Primary buttons, the active page in the rail, the active tab, progress fills |
| `--primary-hover` | `#0F9488` | Hover and pressed state of primary |
| `--primary-light` | `#5EEAD4` | Focus rings and teal accent text on dark surfaces |
| `--on-primary` | `#06201d` | Text and icons on a teal fill, which needs dark text to hold contrast |
| `--link` | `#4DB6F7` | Links, kept in Carpathian's brand blue so a link never reads as a button |

The known risk from the comparison: teal sits closer to the success green than brand blue does. Keep success states as a dotted pill with the word ("Allowed"), never a bare teal or green fill, so state is never carried by hue alone.

## Fixed in every option

Taken unchanged from Carpathian's design system:

| Role | Value |
| --- | --- |
| Ground | `#111827` |
| Deep ground | `#0c121e` |
| Raised surface | white at 4% over the ground |
| Borders | white at 6%, 10% and 20% |
| Text | `#ededed`, `#9ca3af`, `#6b7280` |
| Success | `#22c55e` |
| Error | `#ef4444` |
| Attention | `#F11C6B`, used only for states that need someone's attention, with its text step mixed a third of the way to white |

Never used, in any option: purple in any shade, glassmorphism, gradients, emojis.

## The options

| Option | Primary | Second color | Note |
| --- | --- | --- | --- |
| A. Carpathian Core | `#1B8FF2` | `#4DB6F7` | Identical to Carpathian without the purple |
| B. Routing Teal | `#14B8A6` | `#4DB6F7` for links | Synevyr's own primary, the way Carpathian themes STOP |
| C. Carpathian Security | `#1B8FF2` | `#3DDC84` | Reuses Carpathian's security theme green |
| D. Relay Ember | `#1B8FF2` | `#FFB224` | Reuses the amber from Carpathian's STOP theme |

## Keywords

palette, colors, Carpathian palette, Synevyr variant, console colors, tokens, approval, palette gate, no purple, brand blue, attention pink, teal, security green, amber
