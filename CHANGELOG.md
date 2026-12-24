# Changes

## 0.5

- **Ctrl + Space switches between Bangla and English.** A small sign at the caret and an icon next to the clock (অ or A) show which one is on.
- **Typed in English by mistake?** Select the letters and press F12: `ami valo achi` becomes আমি ভালো আছি. Close Avro first, because it uses F12 too. With nothing selected, apps get F12 as before. Each shortcut can be switched off in Settings.
- **Shobdo remembers what you pick.** Choose another suggestion once, and it comes first the next time. This stays on your PC, never happens in private browser windows, and can be switched off or forgotten under My words.
- A single digit is a number again: `5` gives ৫, not পাঁচ.

## 0.4.1

Safer in a few rare cases. Everyone should update.

- Shobdo now also stays out of PIN boxes that take letters, and types plain English in a password box whose app was too busy to say what it is.
- Clicking a suggestion is safe even if the app switches the keyboard off at that moment.
- A list of words with hidden characters, which could show one thing and type another, is refused.
- The installer no longer reads files by name after you give it administrator rights.
- Installers are built by GitHub from the public code, with a proof you can check.

## 0.4.0

The first public version.

- Phonetic Bangla typing with the spelling rules of Avro, checked against Avro's own code.
- A word ends when you click elsewhere, change the window or use a shortcut. Letters never mix.
- Suggestions at the cursor, with the English you typed always at number 5.
- English words in Bangla letters, and abbreviations letter by letter.
- Your own words, with saving to and loading from a file.
- One window for settings, your words and the guide, in light, dark and high contrast.
- One installer to install, update and remove.

Known problems are listed in the [README](README.md#known-problems).
