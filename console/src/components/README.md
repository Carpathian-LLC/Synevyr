# Console components

Every shape the console draws comes from this folder. Search this list before building a screen, and when a screen needs a shape that isn't here, add it here first and list it below in the same change. Each component takes its colors, spacing and radii from `console/src/styles/tokens.css` through the classes in `base.css`.

| Component | File | Use it for |
| --- | --- | --- |
| `Sidebar` | `Sidebar.tsx` | The navigation down the left: the logo, labeled groups, one item per section, a count badge for work waiting on the user |
| `Page` | `Page.tsx` | One screen: its title, a one-line lead, optional actions on the right, and the content under them |
| `Card` | `Card.tsx` | A group of related content with an optional icon, title, detail line and actions |
| `CardList` | `Card.tsx` | Cards stacked with even spacing |
| `Row`, `RowList` | `Card.tsx` | A list inside a card: status first, then name and detail, then what trails on the right. Data lists are rows in cards, never tables |
| `Stat`, `StatRow` | `Stat.tsx` | A count at the top of a page, with an icon, label, tone and optional link |
| `Progress` | `Stat.tsx` | Step N of M with a bar, for a run in progress |
| `Tabs` | `Stat.tsx` | A segmented control for filters or sub-sections, each with an optional count |
| `RunStatusBadge`, `StepStatusBadge`, `StepStatusMark` | `Status.tsx` | Where a run or step stands, always as an icon and a word, never color alone |
| `Decision` | `Decision.tsx` | An approval waiting on the user: what the run produced, what happens next, and large Approve and Reject buttons |
| `Icon` | `Icon.tsx` | The line icons, drawn here; add a shape to `SHAPES` rather than importing an icon set |
| `Button` | `Button.tsx` | An action, in the `primary`, `secondary`, `danger` or `quiet` kind, optionally with an icon or large |
| `TextField` | `Field.tsx` | A labeled text input with an optional hint under it |
| `SelectField` | `Field.tsx` | A labeled choice from a fixed list of `Choice` items |
| `Notice` | `Notice.tsx` | A message across the page: an error, or a next step the user needs |
| `Pill` | `Pill.tsx` | A short label that always carries a word |

## Keywords

console components, component index, component library, Sidebar, Page, Card, CardList, Row, RowList, Stat, StatRow, Progress, Tabs, status badge, Decision, approval, Icon, Button, TextField, SelectField, Notice, Pill, tokens, base.css, cards not tables
