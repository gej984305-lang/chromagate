# ChromaGate

[English](README.md) | [Русский](README.ru.md) | [Deutsch](README.de.md) | [Español](README.es.md) | [Français](README.fr.md) | Polski | [Português](README.pt.md) | [Türkçe](README.tr.md)

ChromaGate to aplikacja dla Windows, która zmienia kolor i gammę monitora dla konkretnej gry lub programu. Gdy przełączysz się do gry, włącza się jej preset. Gdy wyjdziesz z okna, wraca poprzedni kolor.

Interfejs obsługuje język rosyjski, angielski, niemiecki, hiszpański, francuski, polski, portugalski i turecki. Przy pierwszym uruchomieniu wybiera język systemu Windows, a zmienić go możesz w zakładce "Zaawansowane".

## Co potrafi

- Zapisuje zestaw presetów dla każdej gry: temperatura barwowa, jasność, odcień, kontrast, nasycenie i gamma.
- Włącza preset, gdy okno gry jest aktywne, na monitorze, na którym to okno się znajduje.
- Rozpoznaje okno po nazwie `.exe`, tytule (całym lub częściowym) lub wyrażeniu regularnym. Preset może mieć własny program.
- Przełącza presety klawiszami, skrótami lub przyciskami myszy.
- Pokazuje normalny kolor, gdy przytrzymujesz klawisz porównania.
- Pokazuje przybliżony podgląd na żywo na klatce z okna programu.
- Eksportuje i importuje presety oraz profile w plikach JSON, a profile również jako kody tekstowe `CG2:`.
- Działa w zasobniku systemowym i może uruchamiać się razem z Windows.
- Pozwala pominąć wybrane monitory.

## Wsparcie dla kart graficznych

| Ustawienie | AMD | NVIDIA | Inne |
| --- | --- | --- | --- |
| Nasycenie, odcień | Sterownik (ADL) | Sterownik (NvAPI) | Niedostępne |
| Jasność, kontrast, temperatura | Sterownik (ADL) | Rampa gammy | Rampa gammy |
| Gamma | Rampa gammy | Rampa gammy | Rampa gammy |

Funkcje NvAPI dla nasycenia i odcienia nie są dokumentowane przez firmę NVIDIA, więc aktualizacja sterownika może je zepsuć.

Jeśli na komputerze jest załadowany sterownik AMD, monitor podłączony do karty trzeciego producenta dostaje tylko gammę.

## Instalacja

Wymagany jest 64-bitowy Windows 10 lub nowszy.

1. Pobierz `chromagate.exe` ze strony [Releases](../../releases).
2. Włóż plik do folderu z prawem zapisu, na przykład `D:\Apps\ChromaGate`. Ustawienia zapisują się obok `.exe`, więc unikaj `Program Files`.
3. Uruchom program.

Plik `.exe` nie ma podpisu cyfrowego, więc Windows SmartScreen może wyświetlić ostrzeżenie przy pierwszym uruchomieniu.

## Pierwsze kroki

1. W zakładce "Moje gry" kliknij "Dodaj grę" i wybierz uruchomiony program lub plik `.exe`.
2. Powstaną dwa presety: "Normalny" i "Jasny". F8 przełącza między nimi.
3. Kliknij preset i przesuwaj suwaki. Zmiany działają i zapisują się od razu.

Aby wyłączyć korekcję kolorów, kliknij "Wyłącz kolor" u góry lub w menu zasobnika.

Zamknięcie okna chowa ChromaGate do zasobnika. Aby wyjść, kliknij prawym przyciskiem ikonę w trayu i wybierz "Wyjdź".

## Jeśli Windows odrzuca silną gammę

Windows ogranicza zakres zmian rampy gammy. W zakładce "Zaawansowane" jest przycisk, który zdejmuje to ograniczenie. Pyta o prawa administratora, ustawia `HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\ICM\GdiICMGammaRange` na `256` i działa po ponownym uruchomieniu.

Aby cofnąć zmianę, usuń tę wartość z rejestru i zrestartuj komputer.

## Pliki tworzone przez aplikację

| Plik | Zawartość |
| --- | --- |
| `config.json` | Twoje gry, presety i ustawienia |
| `originals.json` | Kolor każdego monitora przed zmianą przez ChromaGate |
| `config.json.bak`, `originals.json.bak` | Kopia pliku, którego nie udało się odczytać |
| `config.before-import-*.json` | Ustawienia zapisane przed pełnym importem |
| `crash.log` | Szczegóły awarii |

Jeśli aplikacja lub komputer zawieszą się przy aktywnym presecie, uruchom ChromaGate i kliknij "Wyłącz kolor", aby przywrócić zapisane wartości.

## Gry i anti-cheat

ChromaGate nie wstrzykuje kodu do gier ani nie czyta ich pamięci. Zmienia kolor przez sterownik karty graficznej i Windows. Sprawdza aktywne okno, pyta Windows o nazwę pliku procesu i odczytuje klawiaturę oraz mysz na potrzeby skrótów. Do podglądu przechwytuje okno programu wyłącznie wtedy, gdy aktywna jest sama ChromaGate.

Żaden twórca systemów anti-cheat nie zatwierdził tego programu. Sprawdź zasady swojej gry i używaj na własne ryzyko.

## Kompilacja ze źródeł

Zainstaluj [Rust](https://rustup.rs) z narzędziami MSVC i wykonaj:

```bat
cargo test
cargo build --release
```

Gotowy plik powstaje w `target\release\chromagate.exe`. `build.bat` buduje aplikację i kopiuje ją do folderu projektu.

## Podziękowania

Interfejs korzysta z [egui](https://github.com/emilk/egui). Identyfikatory funkcji NVIDIA pochodzą z [NvAPIWrapper](https://github.com/falahati/NvAPIWrapper).

## Licencja

[MIT](LICENSE)
