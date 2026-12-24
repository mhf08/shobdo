<p align="center">
  <img src="assets/shobdo.svg" width="112" alt="The Shobdo logo: the Bangla letter শ in white on green, with a red dot">
</p>
<h1 align="center">Shobdo · শব্দ</h1>
<p align="center"><b>লেখো নিজের মতো</b><br>Type Bangla by its sound, in any 64-bit Windows app.</p>
<p align="center"><a href="../../releases/download/v0.5.0/shobdo-setup.exe"><b>Download for Windows</b></a> · <a href="../../issues/new/choose">Send feedback</a> · <a href="CHANGELOG.md">What is new</a></p>

![The Shobdo window](docs/images/window.png)

Type `ami banglay likhi` and get **আমি বাংলায় লিখি**. If you know Avro Phonetic, you already know Shobdo.

- **Words never mix.** Click somewhere else in the middle of a word and the word is finished. Its letters never get into the next one.
- **Suggestions at the cursor.** Take one with Space, Tab, the keys 1 to 5 or the mouse. Number 5 is always the English you typed.
- **Your spelling when you want it.** A capital letter, as in `baRi`, gives exactly what you spelled: বাড়ি.
- **English words and short forms.** `meeting` gives মিটিং, and `SSC` gives এসএসসি.
- **Two shortcuts.** Ctrl + Space switches between Bangla and English. Typed in English by mistake? Select `ami banglay likhi`, press Ctrl + Shift + Space, and it becomes আমি বাংলায় লিখি.
- **It remembers your picks.** The suggestion you choose comes first the next time.
- **Your own words.** Add names, places, or a few letters that stand for a whole address.
- **Light and private.** About 3 MB, no internet, no account, no tracking.

## Install

You need 64-bit Windows 10 or 11 on an Intel or AMD processor.

1. **[Download Shobdo](../../releases/download/v0.5.0/shobdo-setup.exe)** (one file, about 4 MB). If your browser warns you about it, choose **Keep**.
2. Open `shobdo-setup.exe` from your Downloads folder.
3. If a blue **"Windows protected your PC"** box appears, click **More info**, then **Run anyway**. It appears because Shobdo has no paid signature yet.
4. Click **Install**, then **Yes** when Windows asks for permission.
5. Close Avro if it is running. Otherwise both keyboards react to every key.
6. Press **Win + Space** until Shobdo is chosen. Type `ami` and press Space: you get **আমি**.

If Shobdo does not type in an app that was already open, close that app and open it again.

You do not need the "Source code" files on the [Releases](../../releases) page. That page also has a SHA-256 number for checking the download.

To update, open the newer `shobdo-setup.exe`. To remove Shobdo, go to Windows Settings, **Apps**, **Installed apps**.

The full guide, with every letter, is inside the app: open **Shobdo** from the Start menu.

![The guide with every letter, and the About page](docs/images/guide.png)

## Known problems

- **If popups switch you back to English,** restart Windows once after installing. Until then, press **Win + Space** to return to Shobdo.
- **32-bit apps** do not get the keyboard. Use another keyboard there.
- **The first suggestion is not always the best one.** Pick the right one and it comes first the next time.
- **ARM computers** are not supported.

## Feedback

Tell us about [a problem, a missing word or an idea](../../issues/new/choose). There is a short form for each, in Bangla or English. You need a free GitHub account, and what you write there is public. In the app, **About** has a **Send feedback** link to the same page.

## Privacy

Shobdo has no network code: a test checks the finished files for it. It sends nothing and does not record what you type. It keeps only your settings, your own words, and the suggestions you pick from the list, with the letters you typed for them. They stay in your Windows account on your PC. Picks are never kept in password boxes or in private browser windows that Windows knows about, and you can switch this off or forget them under **My words**. "Send feedback" only opens a web page in your browser, and adds nothing about you or your PC.

## Build it yourself

You need [Rust](https://rustup.rs) and, for the standard toolchain, Microsoft's C++ Build Tools.

```powershell
./dev.ps1 test    # all tests, no installation needed
./dev.ps1 build   # target\release\shobdo-setup.exe
```

[CONTRIBUTING.md](CONTRIBUTING.md) explains how to help, and [docs/design.md](docs/design.md) explains how it works.

## Thanks and licence

Shobdo follows the spelling rules of [Avro Keyboard](https://github.com/mugli/Avro-Keyboard) and uses [riti](https://github.com/OpenBangla/riti) from OpenBangla for many suggestions. It is a separate project, not made or approved by either.

Free and open under the [Mozilla Public License 2.0](LICENSE). See also [where the data comes from](docs/data-sources.md) and the [licences of the libraries](THIRD-PARTY-NOTICES.txt).
