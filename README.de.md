# ChromaGate

[English](README.md) | [Русский](README.ru.md) | Deutsch | [Español](README.es.md) | [Français](README.fr.md) | [Polski](README.pl.md) | [Português](README.pt.md) | [Türkçe](README.tr.md)

ChromaGate ist eine Windows-App, die Farbe und Gamma deines Monitors für ein bestimmtes Spiel oder Programm anpasst. Wechselst du ins Spiel, wird dessen Preset aktiv. Wechselst du weg, kehrt deine vorherige Farbe zurück.

Die Oberfläche unterstützt Russisch, Englisch, Deutsch, Spanisch, Französisch, Polnisch, Portugiesisch und Türkisch. Sie übernimmt beim ersten Start automatisch die Windows-Sprache; auf dem Tab "Erweitert" kannst du sie ändern.

## Was sie kann

- Speichert für jedes Spiel eigene Presets mit Farbtemperatur, Helligkeit, Farbton, Kontrast, Sättigung und Gamma.
- Aktiviert ein Preset, sobald das Spielfenster im Vordergrund ist, auf dem Monitor dieses Fensters.
- Erkennt Fenster anhand von `.exe`-Name, Fenstertitel (vollständig oder teilweise) oder regulärem Ausdruck. Ein Preset kann ein eigenes Programm haben.
- Schaltet Presets per Taste, Tastenkombination oder Maustaste um.
- Zeigt die normale Farbe, solange eine Vergleichstaste gedrückt ist.
- Zeigt eine ungefähre Live-Vorschau auf einem Frame aus dem Programmfenster.
- Exportiert und importiert Presets und Profile als JSON-Dateien sowie Profile als `CG2:`-Textcodes.
- Läuft im Infobereich und kann mit Windows starten.
- Lässt ausgewählte Monitore unverändert.

## Unterstützung für Grafikkarten

| Einstellung | AMD | NVIDIA | Andere |
| --- | --- | --- | --- |
| Sättigung, Farbton | Treiber (ADL) | Treiber (NvAPI) | Nicht verfügbar |
| Helligkeit, Kontrast, Temperatur | Treiber (ADL) | Gammarampe | Gammarampe |
| Gamma | Gammarampe | Gammarampe | Gammarampe |

Die NvAPI-Funktionen für Sättigung und Farbton sind von NVIDIA nicht dokumentiert, daher kann ein Treiberupdate sie unbrauchbar machen.

Ist auf einem PC der AMD-Treiber geladen, bekommt ein Monitor an einer Grafikkarte eines dritten Herstellers nur Gamma.

## Installation

Du brauchst 64-Bit-Windows 10 oder neuer.

1. Lade `chromagate.exe` von der Seite [Releases](../../releases) herunter.
2. Lege sie in einen beschreibbaren Ordner, zum Beispiel `D:\Apps\ChromaGate`. Die Einstellungen werden neben der `.exe` gespeichert, vermeide daher `Program Files`.
3. Starte sie.

Die `.exe` ist nicht digital signiert, daher kann Windows SmartScreen beim ersten Start warnen.

## Erste Schritte

1. Klicke auf dem Tab "Meine Spiele" auf "Spiel hinzufügen" und wähle ein laufendes Programm oder eine `.exe`-Datei.
2. Du erhältst zwei Presets, "Normal" und "Hell". F8 schaltet zwischen ihnen um.
3. Klicke ein Preset an und bewege die Regler. Änderungen werden sofort angewendet und gespeichert.

Um die Farbkorrektur auszuschalten, klicke oben oder im Tray-Menü auf "Farbe aus".

Beim Schließen des Fensters landet ChromaGate im Infobereich. Zum Beenden klicke mit der rechten Maustaste auf das Tray-Symbol und wähle "Beenden".

## Wenn Windows starkes Gamma ablehnt

Windows begrenzt, wie stark die Gammarampe verändert werden darf. Auf dem Tab "Erweitert" gibt es eine Schaltfläche, die dieses Limit aufhebt. Sie fordert Administratorrechte an, setzt `HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\ICM\GdiICMGammaRange` auf `256` und greift nach einem Neustart.

Um das rückgängig zu machen, lösche diesen Registrierungswert und starte den PC neu.

## Dateien, die die App erstellt

| Datei | Inhalt |
| --- | --- |
| `config.json` | Deine Spiele, Presets und Einstellungen |
| `originals.json` | Die Farbe jedes Monitors vor der Änderung durch ChromaGate |
| `config.json.bak`, `originals.json.bak` | Kopie einer Datei, die die App nicht lesen konnte |
| `config.before-import-*.json` | Einstellungen vor einem vollständigen Import |
| `crash.log` | Fehlerdetails bei Abstürzen |

Stürzt die App oder der PC bei aktivem Preset ab, starte ChromaGate und klicke auf "Farbe aus", um die gespeicherte Farbe wiederherzustellen.

## Spiele und Anti-Cheat

ChromaGate injiziert keinen Code in Spiele und liest nicht deren Speicher. Die Farbe wird über den Grafiktreiber und Windows geändert. Die App prüft, welches Fenster aktiv ist, fragt Windows nach dem Dateinamen dieses Prozesses und liest Tastatur- und Maustasten für deine Hotkeys aus. Für die Vorschau nimmt sie das Programmfenster auf, und nur solange ChromaGate selbst aktiv ist.

Kein Anti-Cheat-Anbieter hat sie freigegeben. Prüfe die Regeln deines Spiels und nutze sie auf eigenes Risiko.

## Aus dem Quellcode bauen

Installiere [Rust](https://rustup.rs) mit der MSVC-Toolchain und führe aus:

```bat
cargo test
cargo build --release
```

Die fertige Datei liegt unter `target\release\chromagate.exe`. `build.bat` baut sie und kopiert sie in den Projektordner.

## Danksagungen

Die Oberfläche nutzt [egui](https://github.com/emilk/egui). Die NVIDIA-Funktions-IDs stammen aus [NvAPIWrapper](https://github.com/falahati/NvAPIWrapper).

## Lizenz

[MIT](LICENSE)
