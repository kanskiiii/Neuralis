# Changelog

The part under a version number is shown in the app and on GitHub when that version is released.

## 1.3.1

Fixes an import that seemed to hang in very large folders, and makes them quick.

- After you choose a folder, Neuralis only lists the files. Before, it opened and read every file that might already be in the vault, without showing how far it was
- Files that are already in the vault with the same name, size and date are skipped at once and not read again
- An import that was stopped half way is finished by "Scan all", or by importing the folder again. It goes on with the files that are missing
- Scanning a folder, also at every start, no longer opens each file to see whether it changed
- The progress also moves while files are skipped, and "Scan all" shows it when there is a lot to bring in
- Copying and reading many small files is faster
- Finding similar notes needs much less work
- A vault with more than 60,000 documents could crash Neuralis when the brain was arranged again, also at the start. That is fixed

## 1.3.0

Importing is fast and tells you what it does, and notes can do much more.

- Importing is many times faster. A test folder of 3.4 GB with 25,000 files now takes a little over a minute. The old version was not finished with it after many minutes. Files are read once instead of up to five times and copied several at a time, and every copy is still checked against its original
- Importing shows where it is: looking, copying, reading and connecting, with the percentage, the current file and the time left. The sidebar shows the percentage on every page. At the end you see what is new, what you already had, and which files could not be copied and why
- "Scan all" really looks again. Folders you copied into the vault are now remembered, and what is new or changed in them comes in. A copy that you edited in Neuralis is never overwritten: the new version is put beside it. For folders that you imported with an older version, import them once more, and they are followed from then on. What you already have is not copied twice
- Boxes in notes: `> [!tip]`, `> [!warning]` and eleven more, with a title, inside each other, and with + or - to open and close them
- Show another note, or one part of it, inside a note: `![[Note]]`, `![[Note#Heading]]` and `![[Note#^block]]`. It changes when the other note changes
- Links to a heading or a block: `[[Note#Heading]]`, `[[#Heading]]` and `[[Note#^block]]` go right to that place
- Other names for a note: write `aliases: [Name, Other name]` at its top, and links with these names find it. Search finds them too
- Formulas, written in LaTeX between `$` or `$$`
- Diagrams in a `mermaid` block: flowcharts, sequences, states, classes, mind maps and pie charts. Other kinds are shown as text
- Footnotes: `[^1]` and `^[like this]`
- Four new buttons above the editor: callout, formula, diagram and footnote. After `[[` it also suggests other names, and after `#` the headings of that note
- Checkboxes can be ticked in the finished view
- A picture in a note can have a width: `![[picture.png|300]]`
- Formulas and diagrams are drawn by Neuralis itself. Nothing is loaded from the internet
- A PDF that cannot be read in 20 seconds no longer holds up all other files, and films and archives are not read as text any more
- The colour of a link to a missing note is right again in Polish and Russian
- Everything new is also in Polish and Russian

Your database is updated at the first start, and a copy of the old one is kept beside it.

## 1.2.1

Every light is one of your files, and the whole interface is glass.

- Every point of light in the brain is now a file: a note, a picture, a document or a folder. The specks that only filled up the shapes are gone. Lines are connections and traces, nothing else
- Shapes keep their full size with few files. 100 files draw a loose outline, a few thousand close the surface, and only then the inside fills up
- A new Wormhole: two mouths joined by a throat, with your newest files on the upper rim, your oldest on the lower one, and connections that run through the middle
- Shapes move by themselves: the jellyfish swims, the heart beats, the butterfly flaps, the wormhole and the planet turn. Changing the shape flows from the middle outwards, without a standstill
- Files are lit like small solid balls, and waves of light run through them
- The disc of the Black Hole is made from the light of the files that circle in it
- All charts are redrawn in 2D and 3D: Calendar, Time Spiral, Weave, Sunrise, Portal, Sunburst, Blocks and the plot, which now has a scale that fits your files and a stem under every point
- Eight new backgrounds: Pillars of Dust, Veil, Milky Way, Planet Edge, Threads of Matter, Andromeda, Eclipse and Ion Storm. All earlier ones are still there
- Eight new ready-made looks, among them Einstein Bridge, Totality and Deep Field
- Real switches for the AI: choose the exact model, such as Opus 5.6, Opus 5.5, Sonnet 5.6 or Haiku 5.5, how much effort it puts in, and the fast mode where a model has one
- The whole interface is real glass now. Soft lights in the colours of your theme lie behind every page, panes bend and catch the light at their edges, and a faint light follows the pointer. Buttons, fields, switches, sliders and lists are made of the same glass
- Everything moves smoothly: pages, menus, dialogs, messages, lists and sections open and close with a movement, the mark of the chosen option glides to the next one, and nothing just disappears any more. "Reduce motion" still turns all of it off
- Better colours and contrast: brighter text, dark subject colours are lifted until they can be read, and the timeline has the colours of your theme
- Under every answer you see which model gave it and with which effort
- Settings: a usual model and effort for conversations and for the workspace
- The White theme is really white. No red marks, no orange disc, no coloured lines
- Settings scroll again when the pointer is over the preview
- Radiant shows a beam for each subject when all files are in one folder
- The last words you type are saved even if you close the window at once. Before, up to 0.7 seconds of typing could be lost
- If something could not be saved, Neuralis asks before it closes, restarts or updates
- If another program changes a note while you write in it and you then leave the note, your version is kept as a copy beside it
- A file that you move or rename in Explorer keeps its star, groups and history, also when it is moved while the vault is being read
- A file that was seen while it was still being written no longer stays at 0 B
- A file saved in the moment after a folder was added is no longer missed
- Conversations with an Anthropic API key no longer send back old thinking, which the newest Claude models refuse
- Quicker: pointing at a file among 30,000 moving ones takes about 3 thousandths of a second instead of 19, drawing takes less work, pages out of sight are not laid out again, panels open without a standstill, and only the background you use is loaded
- Stars, motes and other added lights in backgrounds are off. You can turn them on under Appearance, Background
- Everything new is also in Polish and Russian

Your database is updated at the first start, and a copy of the old one is kept beside it.

## 1.1.0

The first public version.

- Your notes and files as a living 3D brain, in 55 styles, among them Black Hole, Portal and Multiverse
- Lights that fly along your connections, with a switch and an amount
- Search, a Markdown editor, templates and a note for each day
- "How are they connected?" lights up the way between two notes
- Claude, OpenAI, Codex, Ollama and your own services as assistants. None can read the vault until you allow it
- English, Polish and Russian
- Updates with one click
