# LangLoc

**Translate indie game texts. One file goes to the translator, one file comes back.**

LangLoc is a small, free, open source app for game developers and translators.
No server, no account, no subscription: the developer and the translators download the same app,
and the texts travel as a single `.langloc` file.

[![LangLoc in 50 seconds: click to watch the video (narrated in Portuguese)](docs/promo.jpg)](https://github.com/SemicolonNotFound/LangLoc/releases/download/v0.1.0/LangLoc-promo-pt.mp4)

▶ [Watch the 50-second video](https://github.com/SemicolonNotFound/LangLoc/releases/download/v0.1.0/LangLoc-promo-pt.mp4) (narrated in Portuguese).

> 🇧🇷 Em português: veja [docs/especificacao.md](docs/especificacao.md).

## Download

Get the installer for your system from the [Releases](https://github.com/SemicolonNotFound/LangLoc/releases) page:

| System | File |
|---|---|
| Windows 10 / 11 | `LangLoc_x.y.z_x64-setup.exe` (or the `.msi`) |
| macOS (Intel and Apple Silicon) | `LangLoc_x.y.z_universal.dmg` |
| Linux | `.AppImage` (any distro) or `.deb` |

The installers are not code-signed yet, so the system warns the first time:

- **Windows:** "Windows protected your PC" → **More info** → **Run anyway**.
- **macOS:** right-click the app → **Open**. If it says the app is damaged, run `xattr -cr /Applications/LangLoc.app` in Terminal.

### Got a `.langloc` file from someone?

Install LangLoc and double-click the file (or use **Open a file** in the app).
Translate on the right, next to the original and its context. When you are done, click **Send back** and return the file it saves to the person who sent it.
Your work is saved as you type, so you can close and continue later.

## How it works

1. **The developer imports** the game texts and saves a `.langloc` project. LangLoc guesses the format and the languages; you check and fix.
2. **Send to translator** makes one file per person: one language, and only the parts they will do (menus to one, dialogue to another).
3. **The translator opens** that file in LangLoc, translates, and clicks **Send back**. Reviewers do the same; their changes become suggestions.
4. **Receive files** joins everything. A text translated two different ways goes to a conflicts screen where you pick one.
5. **Export to the game** writes the texts back into the game's own files, in the same format and shape they came in.

**Your game never reads `.langloc` files.** It is the working file, like a `.psd` next to the `.png`: nothing changes in your game or engine.

### Formats

| Format | Used by | Context from |
|---|---|---|
| JSON key → text, flat or nested (`en.json`, `strings.fr.json`) | most indie games, i18next | — |
| JSON records (dialogue lists, objects with a field per language) | dialogue databases, items | a field you choose |
| CSV / TSV | Godot, Unity, spreadsheets | a column you choose |
| Gettext PO / POT | Godot, open source | `#.` comments |
| XLIFF 1.2 and 2.0 | Xcode, Unity, professional tools | `<note>` |
| ARB | Flutter | `@key.description` |
| `_locales/*/messages.json` | browser extensions | `description` |

Order, comments and fields LangLoc does not know are kept on export.
The app also has a built-in **guide** on writing texts that are easy to translate.

Each text can carry **context** (where it appears, who says it), a **character limit**, and **placeholders** like `{n}` that LangLoc checks.
When an original text changes, its translations are flagged for review.
Translations can come from any language, not only the original: a German game can be translated to English with English context, and other translators read from the English.

## Status

Early (0.1). The whole loop works on desktop: import, send, translate, review, receive and merge, export.
It is developed and tested on Windows; the Mac and Linux builds come from the same code but have had little use so far.

- **Android:** the APK builds, but has not been tried on a phone yet.
- **Interface languages:** English and Português (Brasil). [Add yours](#contributing).
- **Not yet:** ICU plurals (`{n, plural, ...}` shows as plain text), and very large games (tens of thousands of lines) may make the list slow.

## Run it

Needs [Rust](https://rustup.rs) and [Node.js](https://nodejs.org). On Linux, also the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/).

```sh
npm install
npm run dev     # open the app
npm test        # run the tests
npm run build   # installers for this system
```

Command line, for scripts:

```sh
cargo run --example convert -- import path/to/texts game.langloc
cargo run --example convert -- export game.langloc path/to/texts
```

### Android

Needs the Android SDK, NDK and Java 17 ([Tauri's guide](https://v2.tauri.app/start/prerequisites/#android)), then:

```sh
npx tauri android init          # once; creates app/gen/android
npx tauri android build --apk
```

### Releases

Push a version tag (`git tag v0.1.0 && git push --tags`) and GitHub Actions builds the Windows, macOS and Linux installers into a draft release.
Bump the version in `app/tauri.conf.json` first.

## Project layout

| Folder | What is in it |
|---|---|
| `core/` | Rust: the `.langloc` format, importers and exporters, merging. No interface, fully tested. |
| `app/` | Rust: the Tauri window. Only reads and writes files for the interface. |
| `ui/` | The interface: plain HTML, CSS and JavaScript, no build step. |
| `ui/i18n/ui.langloc` | The interface texts, in LangLoc's own format. |

## Contributing

Everything is welcome: code, bug reports, formats your engine uses, and translations.

**Translate LangLoc into your language** with LangLoc itself: open `ui/i18n/ui.langloc` in the app,
add your language, translate, and send a pull request with the file. Every text has context explaining where it appears.

## License

[MIT](LICENSE)
