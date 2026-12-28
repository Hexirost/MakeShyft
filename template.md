# Mini App Prompt Template

A prompt to give Claude when making a mini app for a MakeShyft note. This is a first draft: parts marked **TBD** depend on code that isn't built yet.

## To work out later

- Bridge commands, with examples
- Libraries bundled with MakeShyft
- Shared colors and styles, including dark mode
- A complete example mini app

## Using it

Fill in "What I want" and copy everything below the line.

---

Build a mini app that runs inside a note in MakeShyft, my note-taking app.

## What I want

- **Purpose:** [what it does]
- **What I'll enter:** [information I type or choose]
- **What it should show:** [lists, totals, charts...]
- **What it should remember:** [information kept between visits]
- **Look and feel:** [colors, style, layout]

## Rules it must follow

- Use plain HTML, CSS, and JavaScript. No npm packages, build step, or server.
- It must work offline. Don't load anything from the internet, including fonts, scripts, and images.
- Don't use `localStorage`, `sessionStorage`, IndexedDB, or cookies. They aren't available.
- It must work on a phone and a computer, with touch and with a mouse.
- It can read other notes, but can only save to its own data.
- It can't open files on my device.
- Avoid long-running loops. A frozen mini app gets closed.

## Saving data

- For simple values, use the note's built-in `data` table. Each entry has a `key` and a JSON `value`, such as `"budget"` = `200`.
- For lists of records, define tables in `schema.sql`:
  - Every table needs a text `id` as its primary key. MakeShyft creates the IDs; never count 1, 2, 3.
  - Tables can't be created or changed while the app is running.
- Each SQL command must be a single statement that finishes within 2 seconds. `PRAGMA`, `ATTACH`, and transactions aren't available.
- A single value can be up to 1 MB, and all of the app's data up to 100 MB. Binary values aren't supported.
- How to write numbered versions in `schema.sql`: **TBD**
- Commands for reading and saving data: **TBD**

## What to give me

- The HTML, CSS, and JavaScript files
- `schema.sql`, only if it needs its own tables
- A list of any permissions it needs, such as notifications
- A short explanation of how to use it
