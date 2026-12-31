**The first Mac version of Shobdo (শব্দ), for testing.** Type `ami banglay likhi` and get **আমি বাংলায় লিখি**. It works without the internet and sends nothing.

You need macOS 12 or newer. The same file works on Macs with an Apple chip and with an Intel chip.

*Using Windows? Get Shobdo [here](https://github.com/mhf08/shobdo#install) instead.*

## Install

1. Download **Shobdo-for-Mac.pkg** below and open it. Your Mac says that it cannot check it, because Shobdo has no paid signature from Apple. Click **Done**.
2. Open **System Settings > Privacy & Security**, scroll down and click **Open Anyway**. Then install it.
3. The Shobdo window opens. Click **Add it**, then **Allow**. Your Mac warns that a keyboard could read what you type. Shobdo sends nothing of it anywhere.
4. Click the keyboard sign at the top of the screen and choose **Shobdo**.

If "Add it" does nothing: open **System Settings > Keyboard**, press **Edit** next to Input Sources, then **+**, and add Shobdo. If it is not in the list, log out and in again.

## What is tested

Installing, typing, the suggestion list, your own words and the settings were tested automatically on macOS 15 and macOS 26. **No person has used it on their own Mac yet.** It may have problems in apps such as Safari, Chrome and Word.

Please [tell us what does not work](https://github.com/mhf08/shobdo/issues/new/choose), with your macOS version and the name of the app.

## Remove

Take Shobdo out of Input Sources. In Finder choose **Go > Go to Folder**, type `/Library/Input Methods` and move Shobdo to the Trash.

---

SHA-256 of `Shobdo-for-Mac.pkg`: `HASH`

Built by GitHub from this code. To check: `gh attestation verify Shobdo-for-Mac.pkg --repo mhf08/shobdo`
