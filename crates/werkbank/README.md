# werkbank

Ribbon, Modellbaum und eine gemeinsame Befehlsliste für egui-Anwendungen –
der Rahmen einer Ingenieursanwendung, unabhängig von dem, was sie rechnet.
Zuerst für QuickThermalSim gebaut, aber ohne Abhängigkeit davon: Es braucht
nur `egui`.

```text
cargo run -p werkbank --example demo
```

## Die eine Idee

**Ein Befehl wird einmal beschrieben** – id, Beschriftung, Icon, Tooltip,
Tastenkürzel – in einer `static`-Liste. Ob er gerade laufen darf und warum
nicht, fragt das Paket die Anwendung über `Host`. Ribbon, Kontextmenü,
Tastatur und Befehlssuche zeigen dieselbe Liste und können nicht
auseinanderlaufen: Ein gesperrter Befehl ist überall gesperrt, mit demselben
Grund im Tooltip.

Die Widgets handeln nie selbst. Sie geben die id zurück, die Anwendung führt
sie an *einer* Stelle aus – nach dem Zeichnen, damit sich kein Zustand mitten
im Bild ändert.

## Was drin ist

| Modul | Inhalt |
|---|---|
| `command` | `Command`, `State`, `Host`, `menu_item` (Befehl als Menüzeile), `shortcut_pressed` |
| `ribbon` | Tabs → Gruppen → `Item::Large` / `Item::Stack`; Platzregel `fit` (schmaler → Dropdown → »-Menü, nie flackernd, nichts geht verloren) |
| `tree` | `Node<K>` mit Icon, Farbfeld, Detail, Warnfarbe; Auswahl öffnet die Ordner bis dorthin; Kontextmenü pro Zeile |
| `finder` | Befehlssuche über die übersetzten Beschriftungen und Tooltips |
| `icon` | rund 50 Icons in Code (zwei Farben, folgen dem Thema), `Icon::Custom` für eigene |
| `palette` | Farbrollen; `Palette::from_visuals` als Vorgabe |

Der Zustand der Widgets (offener Tab, aufgeklappte Ordner, eingeklapptes
Ribbon) liegt im egui-Speicher unter der id des Widgets – nicht in der
Anwendung. Deshalb lässt sich alles aus `&self` zeichnen.

## Einbinden

```rust
static COMMANDS: &[Command] = &[
    Command::new("file.save", "Speichern", Icon::Save).shortcut(Modifiers::COMMAND, Key::S),
    // …
];

let state = |id: &str| app.command_state(id);
let text = |s: &'static str| app.translate(s);
let host = Host { commands: COMMANDS, state: &state, text: &text };

let mut run = werkbank::shortcut_pressed(ctx, &host);
let response = Ribbon::new("ribbon", RIBBON).show(ui, &host, |ui| { /* rechts im Tab-Band */ });
run = run.or(response.clicked);
// … Baum, Seiten …
if let Some(id) = run { app.run_command(id); }
```

Die Texte sind Schlüssel für die Übersetzung der Anwendung (`Host::text`).
In QuickThermalSim sind das die deutschen Texte selbst, und ein Test prüft
jede Beschriftung der Liste gegen die Tabelle.

## Herkunft

Platzregel und Beschriftungsumbruch des Ribbons sind aus SolidCraft
übernommen und angepasst (MIT OR Apache-2.0), siehe `THIRD_PARTY.md`.

## Herkunft in QuickQuotation

Kopie aus QuickThermalSim, Branch `ui-ribbon`, Stand `2f58879` (22.10.2026). Änderungen hier bitte dort nachziehen oder das Crate in ein eigenes Repository auslagern, sobald ein drittes Programm es braucht.


## Herkunft in BigFretRS

Kopie aus QuickQuotation, Stand `84cb6d0` (02.12.2026), hier für BigFretRS angepasst:

- `Ribbon::trailing(&[…])`: Befehle, die auf jedem Reiter ganz rechts im Ribbon stehen bleiben (Über, Beenden).
- Zerlegt, ohne das Verhalten zu ändern, damit keine Funktion über RustViews Grenzen liegt: `icon::draw` nach Icon-Gruppen, `Ribbon::groups` in Gruppe, Knöpfe, Beschriftung, »-Menü (gemeinsamer Zeichenkontext `Look`), `tree::Rows::row` in Zeichnen und Reagieren, `Finder::show` in Feld, Tasten und Liste.

## Herkunft in FEMWorkbenchRS

Kopie aus BigFretRS, Stand `e0176f2` (02.12.2026), unverändert übernommen und ab hier eigenständig weitergeführt (keine Abhängigkeit auf BigFretRS). Einzige Änderung: `Cargo.toml` nimmt egui/eframe aus dem Workspace; die Edition bleibt 2021.

## Herkunft in RustView

Kopie aus FEMWorkbenchRS, Stand 24.12.2026. Geändert: egui 0.37 (`Id::unique`), `Ribbon::leading(…)` für die Fensterknöpfe von macOS über der Tab-Zeile, Formatierung mit `cargo fmt`.
