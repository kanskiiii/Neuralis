<h1 align="center"><a href="https://kanskiiii.github.io/Neuralis/"><img src="docs/img/readme-top.webp" alt="Neuralis: your notes and files as a living 3D brain"></a></h1>

<p align="center"><a href="https://github.com/kanskiiii/Neuralis/releases/latest/download/Neuralis-Setup.exe"><img src="docs/img/download.png" width="420" alt="Download for Windows"></a></p>

<p align="center">Free and open source. Everything stays in ordinary files on your own computer.</p>

<p align="center"><a href="https://kanskiiii.github.io/Neuralis/">Website</a> | <a href="https://github.com/kanskiiii/Neuralis/releases">All versions</a> | <a href="CHANGELOG.md">What changed</a></p>

## Every light is one of your files

![The same shape made of 100, 1,200 and 30,000 files](docs/img/readme-fill.webp)

Nothing is added to make it look full. Every point is a note, a picture, a document or a folder, and every line is a real connection. A shape always has its full size: a hundred files draw a loose outline, a few thousand close the surface, and only then the inside fills up.

## Same notes, 55 shapes

![Twelve of the styles: Wormhole, Black Hole, Radiant, Jellyfish, Planet, Heart, Multiverse, Hypercube, Portal, Butterfly, Bloom and Galaxy](docs/img/readme-styles.webp)

In 3D or flat, in 15 colour themes, with sliders for the shape. Every style means something. In the Wormhole your newest files lie on the upper rim and your oldest on the lower one. In the Black Hole the newest circle closest to the edge. Files with the same subject stay together.

### Charts you can walk around in

![Calendar, Weave, Sunburst, Scientific, Time Spiral and Blocks](docs/img/readme-charts.webp)

| Chart | What you see |
| --- | --- |
| Calendar | Every day is a square, and every file lies on the day it last changed. In 3D busy days are towers |
| Weave | All files in one line, every connection an arch above it |
| Sunburst | Rings are your folders, every ray outside is a document |
| Scientific | A plot: last change across, number of connections up, one row per subject |
| Time Spiral | One turn per month, each day as high as it was busy |
| Blocks | Folders as blocks, as large as what they hold |

### Nineteen backgrounds

![Eight of the backgrounds: Pillars of Dust, Milky Way, Planet Edge, Threads of Matter, Andromeda, Eclipse, Veil and Ion Storm](docs/img/readme-backgrounds.webp)

## What it does

![The dashboard](docs/img/dashboard.webp)

**Find**
- Search as you type through names, notes, PDFs and documents. Typing mistakes are forgiven.
- Press Enter, and the brain flies to the file.
- Choose two notes and press "How are they connected?" to light up the way between them.

**Write**
- A Markdown editor with links between notes, a finished view beside it, templates and a note for each day.
- Coloured boxes, formulas, diagrams, footnotes, and other notes shown inside a note, written the same way as in Obsidian.
- An Obsidian vault opens as it is. Everything stays an ordinary file.
- Nothing gets lost: up to 60 earlier versions of every note, deleted files go to the recycle bin, a checked backup every day, and a warning instead of an overwrite when another program changed the same file.

![A note with a box, formulas and a diagram, written on the left and finished on the right](docs/img/notes.webp)

**Bring your files in**

<img src="docs/img/import-close.webp" width="440" align="right" alt="An import at work, with its steps, the percentage and the time left">

- Use folders where they are, or copy or move them into the vault. Every copy is checked.
- You see what happens at every moment, and at the end what is new and what was already there.
- "Scan all" brings in what is new or changed. A copy that you edited is never overwritten.

<br clear="right">

**Understand**
- Subjects are found by themselves and get their own colour.
- The timeline shows your notes as they were on any day.
- Insights lists notes with similar text that are not linked yet, duplicates and links that lead nowhere.

| Search | Timeline | Insights |
| --- | --- | --- |
| ![Search](docs/img/search-close.webp) | ![Timeline](docs/img/timeline-close.webp) | ![Insights](docs/img/insights-close.webp) |

**Ask your own AI**

<img src="docs/img/ai-close.webp" width="440" align="right" alt="The assistant with the model Opus 5.5 and the effort Extra high chosen">

- Claude, OpenAI, Codex, Ollama or any service that speaks the OpenAI format.
- Choose the exact model, such as Opus 5.6 or Opus 5.5, how much effort it puts in, and the fast mode where a model has one.
- Under every answer you see which model gave it and with which effort.
- No AI can read your notes until you allow it for that one.
- A workspace for coding sessions with Claude Code or Codex, with files, changes and a terminal.

<br clear="right">

**Make it yours**

![Appearance: themes, styles and sliders](docs/img/appearance.webp)

- An interface of clear glass that takes on the colours of your theme.
- 39 ready-made looks, or your own, which you can save.
- English, Polish and Russian.
- Updates with one click. [What changed in each version](CHANGELOG.md).

## Install

1. [Download the installer](https://github.com/kanskiiii/Neuralis/releases/latest/download/Neuralis-Setup.exe) and open it. Administrator rights are not needed.
2. Windows may say it does not know the app, because it has no paid certificate. Choose "More info", then "Run anyway".
3. Pick a folder for your notes, or an Obsidian vault you already have.

When a new version is out, an update button appears at the bottom of the sidebar. You can turn the check off under Settings, General. Uninstalling removes only the program. Your notes, settings and backups stay.

## Keys

| Key | Does |
| --- | --- |
| Ctrl+K | Search everything, also styles and actions |
| Ctrl+Shift+P | All commands |
| Ctrl+N | New note |
| Ctrl+Shift+D | Today's note |
| Ctrl+D | 2D or 3D |
| Ctrl+E | Appearance of the brain |
| Ctrl+L | Flying lights on or off |
| Ctrl+Shift+S | Save a picture of the brain |
| Ctrl+B | Hide or show the sidebar |
| Ctrl+J | Activity, terminal, tasks |
| Ctrl+Space | Floating assistant |
| Ctrl+H | Hide the whole interface |

A note in the folder `Templates` becomes a template. `{{title}}`, `{{date}}` and `{{time}}` are filled in. A template called `Daily` is used for today's note.

### Written in notes

| You write | You get |
| --- | --- |
| `[[Note]]`, `[[Note#Heading]]`, `[[Note#^block]]` | A link to a note, or to one place in it |
| `![[Note]]`, `![[Note#Heading]]` | That note, or a part of it, shown right there |
| `aliases: [Other name]` at the top | Links with the other name find this note |
| `> [!tip] Title` | A coloured box. `[!tip]-` starts closed |
| `$x^2$`, `$$x^2$$` | A formula in the line, or on its own |
| A code block called `mermaid` | A flowchart, sequence, state or class diagram, mind map or pie chart |
| `[^1]` and `[^1]: Text`, or `^[Text]` | A footnote |

## AI and privacy

There is no account and no tracking. Neuralis goes online to look for a new version, and for things you ask for, such as using an online AI or saving a web page.

Nothing in the vault is sent to an AI service until you allow it for that service: Settings, AI providers, "May read the vault".

- **Claude** and **Codex** use the Claude Code or Codex program installed on your computer, with the account you signed in to there.
- **Claude API**, **OpenAI** and custom services need an API key, billed separately from a subscription. Keys are kept in Windows Credential Manager.
- **Ollama** runs fully on your computer.
- Claude Code, Codex or Claude Desktop can also use the vault from outside: see Settings, Permissions.

## Build it yourself

Needs Rust, Node 22 and the Visual Studio C++ build tools.

    cd ui && npm ci && npx vite build && cd ..
    cargo build --release -p neuralis -p neuralis-cli --features neuralis/custom-protocol
    cargo test --workspace
    cd ui && npm run check

`crates/core` holds all logic, `crates/cli` the command line and MCP server, `src-tauri` the window, `ui` the interface, `docs` the website. `installer/neuralis.nsi` makes the installer with NSIS.

### Release a new version

1. Change `version` in `Cargo.toml` and add a part with that number to `CHANGELOG.md`.
2. Commit, then push a tag with the same number: `git tag v1.3.0` and `git push origin main v1.3.0`.

GitHub then tests, builds, signs and publishes it, and installed apps offer the update. Signing needs the repository secret `TAURI_SIGNING_PRIVATE_KEY`.

## Licence

[MIT](LICENSE). The typeface is Geist, under the SIL Open Font License.
