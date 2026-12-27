# CodeCrafters grep (Rust — Zero Dependencies)

A clean, zero-dependency ERE regex engine and `grep` CLI in pure Rust (`std` only) covering all base stages and extensions of CodeCrafters **Build your own grep**:

- Literals, `\d`, `\w`, positive/negative character classes `[abc]`/`[^abc]`, ranges `[a-z]`
- Anchors `^` / `$`, wildcard `.`, alternation `(a|b)`
- Quantifiers `+`, `?`, `*`, `{n}`, `{n,}`, `{n,m}` with full backtracking
- Single, multiple, and nested backreferences (`\1`, `\2`, ...)
- Printing matches (`-o`), multi-file search, and recursive directory search (`-r`)
