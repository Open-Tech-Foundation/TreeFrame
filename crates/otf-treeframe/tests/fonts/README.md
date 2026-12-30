# Test fonts

Copied unchanged from `otf-2d-engine-testing/fonts` in the 2D-Engine
repository, which took them from the `otf-fonts` repository's
`corpus/fonts`. The Noto Sans web fonts are `@fontsource/noto-sans` 5.3.1's
Latin subset, for reading WOFF and WOFF2. The emoji font is Debian's
`fonts-noto-color-emoji`, cut to U+1F600 with fontTools: its glyph is a bitmap. All are licensed under the SIL Open Font License 1.1
([OFL.txt](OFL.txt)). They stay out of the published crate.

| File | Format | SHA-256 |
|---|---|---|
| `Cantarell-VF.otf` | CFF2, variable (`wght` 100–800) | `2b77edbd4fef6bb2683dd25dba4c7ba285ad07d6566291623a4225af789a3aaf` |
| `NotoColorEmoji-bitmap.ttf` | CBDT bitmaps, one emoji | `955f437affea281ae7d4b77ef79f3e6edeb9ece1bdc2718d75c0474c4d462156` |
| `NotoSansHebrew-Regular.ttf` | TrueType, static, Hebrew | `436900d5ad77d33e4234247f3076eaecd25b92b9bea0519514f684140e3566a7` |
| `noto-sans-latin-400-normal.woff` | WOFF, TrueType, static, Latin | `18e2e5b23a9bc5e8e636d6c7984b8ac6635aefc1c497ed1c5012f3c637761b91` |
| `noto-sans-latin-400-normal.woff2` | WOFF2, TrueType, static, Latin | `09aee8065d25508f23a4c3d92cd777ac869c52d93fd868a88f025d888a7937d6` |
