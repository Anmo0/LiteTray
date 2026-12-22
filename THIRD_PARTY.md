# Third-party code

## rust-glass

https://github.com/MasterKPG/rust-glass

The optics in `crates/core/src/glass.rs` (the bevel that bends the picture at a pane's edge, the
continuous corners, the order of the light layers, and the starting values of the materials) are
adapted from its shader, under the MIT license:

MIT License

Copyright (c) 2026 Mohammad Amara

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

# Third-party fonts

## IBM Plex Sans Arabic

https://github.com/IBM/plex

`crates/app/fonts/litetray_arabic.ttf` (the Arabic countdowns on the taskbar) is the Medium weight
cut down to the Arabic letters and digits, and renamed "LiteTray Arabic" because its licence keeps
the name "Plex" for the original. SIL Open Font License 1.1, in `crates/app/fonts/OFL.txt`.
