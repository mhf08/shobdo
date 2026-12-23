# Where our data and rules come from

| What | From | License | Where it is used |
|---|---|---|---|
| Spelling rules | [Avro Keyboard](https://github.com/mugli/Avro-Keyboard), `Classes/clsEnglishToBangla.pas` | MPL 2.0 | `crates/engine/src/avro.rs` |
| Expected spellings | Produced by running those rules (`tools/avro_oracle.py`) | MPL 2.0 | `crates/engine/tests/avro_golden.tsv` |
| Dictionary, autocorrect and suffix lists | [riti](https://github.com/OpenBangla/riti), built into the library. They come from Avro | MPL 2.0 | Suggestions |
| English words in Bangla spelling | Written by hand for this project | Ours | `crates/engine/src/english.txt` |

Before adding a word list, add a row here. Do not add GPL data: it would change how we may share the keyboard.
Never add anything a user typed.
