# How the console looks

The approved screens are the images in `docs/specs/<feature>/`. They win over this page. The values are in
[`src/app/app.css`](src/app/app.css), the only place that has them; Tailwind's own colours and sizes are switched off.

## Idea

An instrument in a dark room: neutral surfaces with a trace of blue, one blue for what can be done, and colour
otherwise only for a state. Lines separate things, not boxes. It follows the theme of the system.

## Tokens

| Use | Class |
|---|---|
| Page, menu, something that floats, code | `bg-surface`, `bg-side`, `bg-raised`, `bg-code` |
| What is chosen or under the pointer | `bg-sunken` |
| Text, text beside it, a link | `text-ink`, `text-muted`, `text-link` |
| A line, the edge of a control | `border-line`, `border-control` |
| The one main action of a screen | `Button look="primary"` |
| A state, always with a word | `ok`, `warn`, `bad` through `Status` and `Notice` |
| Sizes of text | `text-title` for the screen, `text-section`, `text-body`, `text-note` |
| Corners | `rounded-control` for what is pressed or typed in, `rounded-box` for a notice or a panel |
| Ids, addresses, commands | `font-mono`. Not for labels |

## Parts

| Part | For |
|---|---|
| `Shell`, `Screen` | The menu, and a screen with its title, the way back and its actions |
| `PagedTable`, `RowLink` | A list. The first column is the name and opens the thing. `from` hides a column on small screens |
| `Loaded`, `Facts` | One thing and what is known about it |
| `Form`, `TextField`, `FormActions` | A form in one column, at most 600 pixels wide |
| `FormSection` | Fields of a long form that are about one thing, under a line and a heading. Short ones in 2 or 3 `columns` |
| `Choices` | One of a few things that are worth comparing, each with a note at the end of its line |
| `Entrance`, `Submit` | What somebody sees who is not signed in: 340 pixels in the middle, the button as wide as the fields |
| `Button`, `ButtonLink` | `primary` once on a screen, `plain`, `quiet` for a way out, `danger` for what cannot be undone |
| `ActionButton` | A button that changes something. It is busy meanwhile and sends once |
| `isIconOnly` on a button | Where the same button is on every screen. Its text is still its name and its tooltip |
| `Copy` | An id or another text for a machine, with a button that copies it |
| `Notice`, `ActionError` | Something to know before going on; an action that was refused |
| `Status` | An icon and a word. In a list, and beside the title through `status` of `Screen` |
| `Empty` | What will be here, and the way to the first one |

Not there yet: menu, dialog, tabs, toast, upload, chart. Each comes with the slice that shows it first, and
gets a line here.

## Rules

- Space: 20 pixels between the parts of a screen, 24 between fields, 6 between a label and its field.
- Movement: 150 ms, only when something changes. Nothing moves when a page opens.
- Loading: lines in the shape of the content, after 150 ms. A button shows that it is busy.
- Small screens: the menu opens over the page, a table keeps its name and state.
- Every state is captured in both themes with `look()` in `verify/`.
