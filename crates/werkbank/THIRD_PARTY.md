# Fremder Code in `werkbank`

## SolidCraft

- Quelle: <https://github.com/tangency-labs/solidcraft>, Stand `975a08c` (Oktober 2026)
- Lizenz: MIT OR Apache-2.0 (hier unter MIT übernommen)
- Übernommen und angepasst:
  - die Platzregel des Ribbons, `fit` / `shrink` / `Plan` in `src/ribbon.rs`, aus `crates/ui-egui/src/toolbar.rs`. Neu ist die Mindestbreite einer Gruppe durch ihre Beschriftung.
  - das Umbrechen und Kürzen der Button-Beschriftungen (`label_lines`, `large_width`) aus derselben Datei.
- Als Vorbild, ohne Code zu übernehmen:
  - die eine Befehlsliste, aus der Ribbon, Menüs, Tastatur und Skripte lesen;
  - das Sammeln der Aktionen beim Zeichnen und das Ausführen danach.

```text
MIT License

Copyright (c) 2026 SolidCraft contributors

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
