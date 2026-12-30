// After the installer is built and signed: writes what the app's updater reads (latest.json) and the text of the release.
//   node tools/release.mjs check v1.2.3   the tag, Cargo.toml and CHANGELOG.md have to agree
//   node tools/release.mjs write
import { readFileSync, writeFileSync } from 'node:fs'
const at = (p) => new URL(`../${p}`, import.meta.url), read = (p) => readFileSync(at(p), 'utf8').replaceAll('\r\n', '\n')
const version = /^\[workspace\.package\][^[]*?^version = "(.+?)"/ms.exec(read('Cargo.toml'))[1]
const notes = read('CHANGELOG.md').split(/^## /m).find((x) => x.startsWith(`${version}\n`))?.slice(version.length).trim()
if (!notes) throw new Error(`CHANGELOG.md has no part "## ${version}"`)
const [what, tag] = process.argv.slice(2)
if (what === 'check') {
  if (tag && tag !== `v${version}`) throw new Error(`The tag is ${tag}, but Cargo.toml says ${version}`)
  console.log(version)
} else {
  const url = `https://github.com/kanskiiii/Neuralis/releases/download/v${version}/Neuralis-Setup.exe`
  writeFileSync(at('dist-win/latest.json'), JSON.stringify({ version, notes, pub_date: new Date().toISOString(), platforms: { 'windows-x86_64': { signature: read('dist-win/Neuralis-Setup.exe.sig').trim(), url } } }, null, 2))
  writeFileSync(at('dist-win/notes.md'), `${notes}\n\n**[Download the installer](${url})** for Windows 10 and 11. If Windows says it does not know the app, choose "More info", then "Run anyway".\n`)
}
