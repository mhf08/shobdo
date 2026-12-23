# Helping with Shobdo

**No code needed:** report [a problem or a missing word](../../issues/new/choose). A good report has the letters you typed, what you got, and what you expected.

**With code**

1. For anything larger than a small fix, open an issue first, so that nobody works for nothing.
2. Read [AGENTS.md](AGENTS.md). It is short and holds the map, the commands and the rules that must not be broken, for people as well as for coding agents.
3. Add a test. Most of them read "these keys in, this text out" and need no Windows code.
4. Run `./dev.ps1 test`. If you changed the keyboard itself, also run `./dev.ps1 check`, and try the matching rows of [docs/manual-tests.md](docs/manual-tests.md).

**Words and data**

- English words in Bangla letters: `crates/engine/src/english.txt`.
- Word lists must allow free use, also commercial. No GPL data. Add a row to [docs/data-sources.md](docs/data-sources.md).
- Never add text that somebody typed in private.

Your contribution is shared under the [Mozilla Public License 2.0](LICENSE), like the rest.
