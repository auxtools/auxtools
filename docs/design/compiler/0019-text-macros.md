# Encoding text macros with BYOND's sentence, color, and embed rules

DreamMaker encodes text macros and embedded values into strings with `0xFF` codes and resolves some
of them, such as sentence-start capitalization, at compile time. Because the encoded string goes
into the string table, a single-byte difference changes the string ID, the bytecode, and the
runtime text.

## Sentence start

- Closing a tag restores the sentence-start state from before the tag. A lone `>` restores the state
  from the last tag start, or the string's initial state.
- Sentence detection reads a color macro's code byte as a character: blue (code `33`, `!`) starts a
  sentence, green and black (codes `32` and `34`, space and quote) leave the state unchanged, and
  every other color code ends the sentence start.

## Colors, styles, and embeds

- A new color ends the previous color, repeating a style ends that style, and repeating the current
  color resets all colors with code `30`. A macro that ends a color or style removes the space
  before it instead of the space after it.
- In `\ref [x]`, the space goes before the macro, and the macro consumes the value right after it.
- `\th` immediately after an embedded value turns it into an ordinal, replacing the value's embed
  code.
- Only the first reference macro applies to the next embedded value, unless an earlier article
  already consumed that value.
- `\ ` produces nothing and marks the end of a line continuation's indentation.
- DreamMaker encodes a byte escape `\xNN` as the UTF-8 of U+00NN rather than the raw byte, so
  `"\xff\x41"` becomes `C3 BF 41`. dmasm does the same.

## Applies to

- `dmasm/compiler/src/compiler/strings.rs`: `text_byte`, `push`, and macro handling
