# Test checklist for real apps

The automated tests cover the rest. These need a person, because Avro ignores
simulated keys and every app handles text in its own way.

**Before you start**
- Run `./dev.ps1 build`, then `./dev.ps1 install`, and accept the Windows admin prompt.
- **Exit Avro** (or switch it to English). Otherwise both keyboards act on every key.
- Close and reopen Notepad, Word and Chrome.
- Press **Win+Space** and choose **Shobdo**.

## 1. In every app

| # | Do this | Expected | Notepad | Word | Chrome |
|---|---|---|---|---|---|
| 1 | Type `ami banglay likhi` | আমি বাংলায় লিখি. Readable at every letter, never boxes. The word being typed is underlined, except in Notepad | | | |
| 2 | Look at the list while typing | Just below the word, never covering it | | | |
| 3 | Type `ami`, **click** elsewhere in the text, type `tumi` | আমি stays as it was. তুমি appears where you clicked | | | |
| 4 | Type `ami`, Alt+Tab away and back, type `tumi` | আমিতুমি, nothing lost | | | |
| 5 | Type `ami`, press the left arrow, type `k` | The arrow moves the caret. আমি does not change into another word | | | |
| 6 | Type `ami`, press Enter | One new line | | | |
| 7 | Type `bari`, press Tab a few times, then Space | The word changes with each Tab. Space keeps it | | | |
| 8 | Type `bari4` | The fourth suggestion goes in | | | |
| 9 | Type `meeting5` | `meeting` stays in English | | | |
| 10 | Type `bari`, click a suggestion with the mouse | It goes in, and you can keep typing | | | |
| 11 | Type `ami`, then Ctrl+A, then Ctrl+C | All text is selected and copied | | | |
| 12 | Type `ami`, press Backspace 3 times, then once more | Letters go one by one, then the text before it | | | |
| 13 | Type a word, a space, then Ctrl+Z a few times | Undo works and does not damage other text | | | |
| 14 | Type quickly for a minute | No lost, doubled or late letters | | | |
| 15b | Type `very`, then `nice` | ভেরি is first. For `nice`, নিচে is first and নাইস second | | | |
| 15 | Type near the bottom and right edge of the screen | The list stays fully visible | | | |

## 2. Word only

| # | Do this | Expected | Result |
|---|---|---|---|
| 16 | Type in a table cell, then click another cell in mid-word | The word stays in its own cell | |
| 17 | Turn on Track Changes and type a sentence | One insertion per word, not one per letter | |
| 18 | Type over selected text | The selection is replaced | |

## 3. Chrome only

| # | Do this | Expected | Result |
|---|---|---|---|
| 19 | Messenger or WhatsApp Web: type `ami`, press Enter | The message is sent once, with আমি complete | |
| 20 | Google Docs: rows 1, 3 and 7 above | Same as above | |
| 21 | Address bar: type `ami` | Works. The site suggestions do not break the word | |
| 22 | Any password box | Plain English letters, no list | |
| 23 | Type `ami`, press Ctrl+Tab, type `tumi` in the other tab | No letters carried over | |

## 4. Windows

| # | Do this | Expected | Result |
|---|---|---|---|
| 24 | Win+Space | Switches between English and Bangla | |
| 25 | Notepad started as administrator | Typing works | |
| 26 | Start menu search | Typing works | |
| 27 | A second monitor with another scale, if you have one | The list has the right size and place | |
| 28 | Switch Windows between light and dark, then type a new word | The list changes with it, with soft corners | |
| 29 | Turn on a Windows contrast theme and type | The list uses the theme's colours and is easy to read | |
| 30 | Look at the keyboard list (Win+Space) and at "Shobdo" in the Start menu | Both show the green logo, with slightly round corners. There is one Shobdo entry | |
| 31 | Open Shobdo from the Start menu, go to Settings, choose Shobdo with Win+Space, type `shundor` in the box, press Space. Choose Exact spelling and type it again | সুন্দর, then শুন্দর | |
| 32 | With the settings window open, type in Notepad after each change | The next word follows the change, no restart needed | |
| 33 | Settings: use only Tab, the arrow keys and Space | Every choice can be reached and changed | |
| 34 | In the settings box, type `bari`, press Tab | The list moves on. The focus stays in the box | |
| 35 | Choose Shobdo. Open and close a save box, a message, the Start menu, a permission request | Shobdo is still chosen each time | |
| 36 | Type `SSC`, `pdf`, `very.` | এসএসসি, পিডিএফ, ভেরি। | |
| 37 | My words, with Shobdo chosen: type a name in the first box, letters in "You type" | Bangla in the first box, English letters in the second | |
| 38 | Add a word, then type its letters in Notepad, already open. Remove it and type again | First it is number 1, then it is gone | |
| 39 | Settings, Colours: Light, Dark | The whole window changes at once | |
| 41 | Windows Settings, Apps, Installed apps: remove Shobdo, then install it again | It leaves the list and Win+Space, then comes back. Own words are kept unless you ticked the box | |
| 42 | About: Send feedback | The browser opens the page with the forms | |
| 40 | Every page: use only Tab, the arrow keys, Enter and Delete. Then with Narrator (Win+Ctrl+Enter) | Everything can be reached, and the guide is read aloud | |

If an app crashes: note the app and what you typed, run `./dev.ps1 uninstall`, and report it.
