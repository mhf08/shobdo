# How Shobdo works

## The idea

Older phonetic keyboards for Windows watch every key with a keyboard hook, type into the app, and correct themselves by pressing Backspace. They do not learn about a mouse click inside the same window, so letters of an old word can get mixed into the next place you type.

Shobdo is a **text service** (TSF), the kind of keyboard Windows itself uses for Japanese and Chinese. The word you are typing is a *composition*: the app and Windows both know exactly where it is. Shobdo changes that text directly and never presses Backspace.

```
App (Notepad, Word, Chrome)
  └─ bangla_tsf.dll      Windows loads it into each app
       ├─ keyboard       talks to Windows: keys, composition, focus, the list
       ├─ session        when a word starts, changes and ends (no Windows code)
       └─ engine         letters to Bangla words (no Windows code)
shobdo-settings.exe      settings, own words, guide
shobdo-setup.exe         installs, updates and removes
```

## The main rule

Letters are kept only while a composition is alive. When one of these happens, the word stays as it looks and its letters are forgotten:

| What happens | How Windows tells us |
|---|---|
| The app ends the composition, often after a click | `ITfCompositionSink::OnCompositionTerminated` |
| The caret leaves the word | `ITfTextEditSink::OnEndEdit` |
| Another field or tab | `ITfThreadMgrEventSink::OnSetFocus` |
| Another app | `ITfThreadFocusSink::OnKillThreadFocus` |
| A shortcut with Ctrl, Alt or Win | The key itself |
| Space, Enter, punctuation, arrows | The key itself |

On every key, Shobdo also checks that the caret is still at the end of the word.

## Suggestions

- **Exact spelling** follows Avro's own rule code (`crates/engine/src/avro.rs`). It is compared with results produced by that code, and is always in the list.
- **Other suggestions** come from riti's dictionary, autocorrect and endings.
- **English words** in Bangla letters come from a list written for Shobdo, abbreviations from the names of the letters.
- **Your own words** come first.

A public test with 9,116 words that other people wrote in English letters (Dakshina, by way of Aksharantar) showed what to improve: riti offers the right word first for 33.9% of them, and does not offer it at all for 57.9%. Many are names and rare words, so everyday typing does better. Next steps are word frequency, a larger dictionary, looser spellings, and learning on the PC itself.

## Limits

`./dev.ps1 check` tests them:

- keyboard at most 4 MB, window at most 1 MB, installer at most 6 MB
- at most 10 MB of memory added to an app
- the keyboard handles 99% of keys in under 5 ms; with all drawing in a real text box, 99% in under 16.7 ms
- no Windows networking library in any of the files

## Safety

- A mistake must not close the app: every place where Windows calls the keyboard catches a panic.
- No composition and no suggestions in password boxes. No log of keys or text, not even in test builds. The one thing kept is a suggestion the user picked, with its letters: a file in the user's own folder, not in private windows, and only while the user wants it.
- The installer starts with ordinary rights. Only the part that writes to Program Files and registers the keyboard asks for more.

## Choices

- **Rust:** the keyboard is loaded into every app, so it must be small, start at once and make memory mistakes hard.
- **No browser engine or UI framework:** the windows are drawn with plain Windows calls.
- **MPL 2.0:** the same licence as Avro and riti. No GPL data, so that everybody can use Shobdo freely.

## On the Mac

The Mac version is being tested and is not released yet. It uses the same spelling, suggestions, choices and guide. Only what touches the system is different.

- macOS starts Shobdo as one small program for all apps. It gets each key from the app in front, and the word being typed belongs to the text box it was started in.
- The Shobdo window is a second program inside the first, so the keyboard stays small and Shobdo can be used in its own window.
- The user's words, choices and picks are three files in `~/Library/Application Support/Shobdo`. Picks made in a web browser are never kept there, because a Mac browser does not say whether its window is private.
- macOS, not Shobdo, switches between keyboards. So there is no Ctrl + Space, but Control + Shift + Space turns selected letters into Bangla as on Windows.
- Shobdo has no paid signature from Apple. The user allows it once in System Settings.
