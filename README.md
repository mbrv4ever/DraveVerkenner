# DraveVerkenner

Een snelle verkenner voor je bestanden, met grote, duidelijke knoppen en een voorbeeldscherm. Kijken, zoeken, openen en ordenen.

![DraveVerkenner](docs/scherm.jpg)

## 🎬 Uitlegvideo

[![Uitlegvideo DraveVerkenner](https://dravenlock.nl/video/DraveVerkenner.jpg)](https://dravenlock.nl/video/DraveVerkenner.mp4)

[▶ Bekijk de uitlegvideo](https://dravenlock.nl/video/DraveVerkenner.mp4) (ongeveer 1,5 minuut, Nederlands)

*Categorie: Tools en kantoor · versie 1.1*

## ⬇️ Downloaden (Windows, niets installeren)

### [👉 Download DraveVerkenner 1.1](https://github.com/mbrv4ever/DraveVerkenner/releases/latest)

1. Klik op de link en download het **.zip**-bestand.
2. Pak het uit: rechtsklik → **Alles uitpakken...**
3. Dubbelklik op **DraveVerkenner.exe**.

> Zie je een blauw scherm "Windows heeft uw pc beschermd"? Klik op **Meer informatie** → **Toch uitvoeren**.

## Wat kan het?

- **Snel naar:** Bureaublad, Documenten, Downloads, Afbeeldingen, Muziek, Video's (Windows vertelt zelf waar ze staan).
- **Mijn plekken:** zet je eigen mappen vast met *+ Deze map vastzetten*.
- **Schijven:** alle schijven, ook een USB-stick of netwerkschijf, verschijnen vanzelf.
- **Voorbeeld:** klik op een plaatje of tekstbestand en je ziet het meteen rechts.
- **Zoeken** op (een deel van) de naam, ook in alle mappen eronder.
- **Ordenen:** nieuwe map, naam wijzigen (de extensie blijft), verplaatsen, kopiëren. Meer kiezen met vakjes, Ctrl/Shift of een kader slepen.
- **Rechtsklik (nieuw in 1.1):** op een lege plek *Nieuw* (map, tekstdocument en meer, dezelfde soorten als in Windows), *Plakken*, *Vernieuwen* en *Eigenschappen*; op een bestand ook *Knippen*, *Kopiëren* en *Eigenschappen*.
- **Klembord (nieuw):** Ctrl+C, Ctrl+X, Ctrl+V, samen met de gewone Windows Verkenner (hier kopiëren, daar plakken).
- **Slepen (nieuw):** gekozen bestanden naar een map of plek slepen (Ctrl = kopiëren), en van je bureaublad naar binnen slepen.
- **Tabbladen (nieuw):** meerdere mappen tegelijk open; sleep bestanden op een tabblad om ze daarheen te zetten.
- **Veilig:** verwijderen gaat **altijd** naar de Prullenbak, en er wordt nooit iets overschreven zonder te vragen.
- **Draagbaar:** niets in AppData of het register. Je plekken staan in `cache` naast het programma.
- Nederlands of Engels, vanzelf volgens je Windows. Snelgids in beide talen in `docs/`.

## English

A fast file explorer with large, clear buttons and a preview pane. Quick access to your known folders, your own pinned places and all drives. Deleting always goes to the Recycle Bin; nothing is overwritten without asking. Version 1.1 adds a right-click menu with New (the same file types as Windows), Cut/Copy/Paste via the real Windows clipboard, drag and drop onto folders and from the desktop, and tabs. Portable, no installation. Dutch or English, following your Windows language. See `docs/DraveVerkenner-QuickGuide.pdf`.

## Vanaf de broncode

Geschreven in **Rust** (eframe/egui). Bouwen voor Windows:

```
cargo build --release
```

(Vanaf Linux: `cargo build --release --target x86_64-pc-windows-gnu` met mingw-w64.)  
Testen zonder venster: `DraveVerkenner.exe --zelftest` (uitslag in `cache\zelftest.txt`).

## Licentie

Vrije software onder de **GNU GPL v3.0** (zie [LICENSE](LICENSE)). Gemaakt door **Dravenlock** (Roger & Claudio). Donaties welkom, nooit verplicht: [paypal.me/roger076](https://paypal.me/roger076) · service@dravenlock.nl
