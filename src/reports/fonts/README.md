# Report fonts

Visual exports embed these files so they look the same on every machine.

- `sans-*.woff2` comes from [Inter](https://github.com/rsms/inter) under the licence in `OFL-Inter.txt`.
- `mono.woff2` comes from [JetBrains Mono](https://github.com/JetBrains/JetBrainsMono) under the licence in `OFL-JetBrainsMono.txt`.

They are static Latin subsets with their own family names, so an installed copy of either font is never used by mistake. Other scripts use the reader's system fonts. Run `build.py` to rebuild them after a font package update.
