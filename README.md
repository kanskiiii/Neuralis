<h1 align="center"><a href="https://kanskiiii.github.io/Neuralis/"><img src="docs/img/readme-top.webp" alt="Neuralis: your notes and files as a living 3D brain"></a></h1>

<p align="center"><a href="https://github.com/kanskiiii/Neuralis/releases/latest/download/Neuralis-Setup.exe"><img src="docs/img/download.png" width="420" alt="Download for Windows"></a></p>

<p align="center">Free and open source. Everything stays in ordinary files on your own computer.</p>

<p align="center"><a href="https://kanskiiii.github.io/Neuralis/">Website</a> | <a href="https://github.com/kanskiiii/Neuralis/releases">All versions</a> | <a href="CHANGELOG.md">What changed</a></p>

## Same notes, 55 shapes

![Twelve of the styles: Black Hole, Radiant, Jellyfish, Planet, Heart, Multiverse, Hypercube, Portal, Butterfly, Blocks, Bloom and Galaxy](docs/img/readme-styles.webp)

## What it does

- **Shows your files as a brain.** Every point is a file and every line is a real connection. There are 55 styles, 15 colour themes and sliders for the shape, in 3D or flat.
- **Finds anything as you type**, also inside PDFs and documents. Typing mistakes are forgiven.
- **Lets you write**: a Markdown editor with links between notes, templates and a note for each day. An Obsidian vault opens as it is.
- **Explains connections.** Choose two notes and press "How are they connected?".
- **Works with your own AI**: Claude, OpenAI, Codex, Ollama or any service that speaks the OpenAI format.
- **Updates itself** with one click, and speaks English, Polish and Russian.

![The dashboard](docs/img/dashboard.webp)

| Search | Editor |
| --- | --- |
| ![Search](docs/img/search-close.webp) | ![Editor](docs/img/editor-close.webp) |
| **Timeline** | **Insights** |
| ![Timeline](docs/img/timeline-close.webp) | ![Insights](docs/img/insights-close.webp) |

![Appearance: themes, styles and sliders](docs/img/appearance.webp)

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
2. Commit, then push a tag with the same number: `git tag v1.2.0` and `git push origin main v1.2.0`.

GitHub then tests, builds, signs and publishes it, and installed apps offer the update. Signing needs the repository secret `TAURI_SIGNING_PRIVATE_KEY`.

## Licence

[MIT](LICENSE). The typeface is Geist, under the SIL Open Font License.
