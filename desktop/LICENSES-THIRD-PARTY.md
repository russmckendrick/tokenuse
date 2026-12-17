# Third-party software and assets

## Linux GLib bindings

Linux desktop builds use [glib 0.18.5](https://crates.io/crates/glib/0.18.5) from the gtk-rs Project with [the upstream iterator fix](https://github.com/gtk-rs/gtk-rs-core/pull/1343). The vendored source includes the project's [copyright notice](src-tauri/vendor/glib/COPYRIGHT) and [MIT license](src-tauri/vendor/glib/LICENSE).

## 3D relationship graph

The desktop relationship explorer uses
[`3d-force-graph`](https://github.com/vasturiano/3d-force-graph)
(Copyright © 2017 Vasco Asturiano) and
[`three.js`](https://github.com/mrdoob/three.js)
(Copyright © 2010–2026 three.js authors). Both are distributed under the MIT
License:

```
Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## Lobe Icons (`src/icons/vendor/`)

The provider and tool marks under `src/icons/vendor/` are vendored from
[`@lobehub/icons-static-svg`](https://github.com/lobehub/lobe-icons)
(Copyright © 2023 LobeHub, MIT License). `cursor.svg` is adapted to a
single-color `currentColor` silhouette to fit the dark theme.

The brand logos themselves remain trademarks of their respective owners
(Anthropic, OpenAI, Google, GitHub, Cursor, xAI, Meta) and are used here
solely to identify those providers' models and tools in a local dashboard.

```
MIT License

Copyright (c) 2023 LobeHub

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```
