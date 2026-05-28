# krkr-save-tools

A command-line tool for parsing and modifying Kirikiri engine game saves (`.ksd` files).

Supports all three Kirikiri scramble modes (mode 0/1/2), where mode 2 uses zlib compression.

## Usage

```bash
# Parse a save file into editable text
cargo run -- dump <input.ksd> [output.txt]

# Pack a text file back into a save
cargo run -- pack <input.txt> [output.ksd]
```

When the output path is omitted, the input filename with the extension replaced is used.

## Example

```bash
cargo run -- dump saves/origin/remote/datasu.ksd saves/output/datasu.txt
# Edit saves/output/datasu.txt
cargo run -- pack saves/output/datasu.txt saves/output/datasu.ksd
# Place the generated .ksd back into the game's save directory
```

## Save Format

`.ksd` file structure:

| Offset | Size | Content |
|--------|------|---------|
| 0x00 | 2B | Magic: `FE FE` |
| 0x02 | 1B | Mode: `00`=scramble0, `01`=scramble1, `02`=zlib compressed |
| 0x03 | 2B | BOM: `FF FE` (UTF-16 LE) |
| 0x05 | ... | Mode 0/1: scrambled UTF-16 data; Mode 2: see below |

Mode 2 (zlib compressed) additional structure:

| Offset | Size | Content |
|--------|------|---------|
| 0x05 | 8B | Compressed length (i64 LE, includes 2B zlib header) |
| 0x0D | 8B | Uncompressed length (i64 LE) |
| 0x15 | 2B | zlib header (`78 9c`) |
| 0x17 | ... | raw deflate data |

Decompressed data is UTF-16 LE encoded TJS script.

## Reference

Format reverse-engineered from [KirikiriTools](https://github.com/arcusmaximus/KirikiriTools) `KirikiriDescrambler`.
