# Han shaping fixture

`NotoSansCJKjp-subset.otf` is a subset of [Noto Sans CJK JP Regular 2.004](https://github.com/notofonts/noto-cjk/blob/main/Sans/OTF/Japanese/NotoSansCJKjp-Regular.otf),
© 2014–2021 Adobe, under the [SIL Open Font License 1.1](OFL.txt).
The GSUB `locl` feature keeps regional forms of 骨 and 直 in the same font.
The digits and Latin letters overlap the default test font to check fallback order.

To reproduce it, run this command in a scratch virtual environment with
`fonttools==4.69.1` installed.

```sh
pyftsubset NotoSansCJKjp-Regular.otf --text=" ABCabc0123456789骨直道" \
  --layout-features=locl --output-file=NotoSansCJKjp-subset.otf
```
