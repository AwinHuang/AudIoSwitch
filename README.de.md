# AudIoSwitch

[English](README.md) · [繁體中文](README.zh-TW.md) · [日本語](README.ja.md) · **Deutsch** · [Français](README.fr.md) · [Español](README.es.md)

**Mehrere Geräte, ein Tastenkürzel für jeden Wechsel.**

Am Schreibtisch nutzt du Lautsprecher, für Besprechungen ein Headset und zum Spielen ein eigenes Mikrofon? Speichere jede Kombination aus Windows-Standardausgabe und -eingabe als Profil. Wie bei `Alt+Tab` hältst du die Tasten für die Vorschau und lässt zum Wechseln los. Beim Filmabend kannst du den Ton zum Fernseher schicken und das Mikrofon beibehalten.

[**Portable ZIP für Windows x64 herunterladen**](https://github.com/AwinHuang/AudIoSwitch/releases/latest) · Wähle unter **Assets** die Datei mit der Endung `-windows-x64.zip`.

![Switcher mit Profilen für Arbeit, Besprechung, Spiel und Film](docs/assets/readme/de/switcher-light.png)

„Arbeit“ ist aktiv. Beim Loslassen der Tasten wird das türkis umrandete Profil „Besprechung“ aktiviert. Die Aufnahmen zeigen simulierte Geräte.

[Dunkles Design](docs/assets/readme/de/switcher-dark.png) · [Profile](docs/assets/readme/de/profiles.png) · [Profil bearbeiten](docs/assets/readme/de/editor.png)

<details>
<summary>Wechsel von „Arbeit“ zu „Spiel“ und zurück ansehen (GIF)</summary>

![Die Vorschau zeigt zuerst „Besprechung“, dann „Spiel“. Nach dem Wechsel zu „Spiel“ geht es in umgekehrter Reihenfolge zurück zu „Arbeit“.](docs/assets/readme/de/switcher.gif)

</details>

[Installation](#installation) · [Erster Wechsel](#erster-wechsel) · [Tastenkürzel](#tastenkürzel) · [Personalisierung](#personalisierung) · [Häufige Fragen](#häufige-fragen) · [Updates und Sicherungen](#updates-und-sicherungen) · [Entwicklung und Lizenz](#entwicklung-und-lizenz)

## Installation

Unter Windows 11 x64 getestet. Einige Gerätekombinationen sind noch in Prüfung. Entpacke die ZIP aus den [Releases](https://github.com/AwinHuang/AudIoSwitch/releases) in einen beschreibbaren Ordner und starte `AudIoSwitch.exe`. Die Einstellungen liegen standardmäßig neben der EXE. Vergleiche die SHA-256-Prüfsumme mit der passenden Datei `.zip.sha256`. **Source code (zip)** und **Code → Download ZIP** enthalten nur Quellcode.

**Sprache ändern** — Wähle unter **Einstellungen → Allgemein → Anzeigesprache** deine Sprache oder **Systemsprache**. Mit **Einstellungen speichern** gilt die Auswahl sofort. Alle sechs Sprachen funktionieren offline.

### Aus dem Quellcode bauen

Installiere Visual Studio Build Tools mit **Desktopentwicklung mit C++**, MSVC und Windows SDK sowie die Rust-MSVC-Toolchain über [rustup](https://rustup.rs/). Klone oder entpacke das Projekt. Führe in PowerShell im Ordner mit `Cargo.toml` den Befehl `cargo build --release --locked` aus. Kopiere `target\release\AudIoSwitch.exe` vor dem Start in einen separaten beschreibbaren Ordner, damit `cargo clean` deine Einstellungen erhält.

## Erster Wechsel

1. Aktiviere Lautsprecher und USB-Mikrofon. Klicke auf **Profile → Aktuelle Geräte übernehmen**. Nenne das Profil **Arbeit**, prüfe beide Geräte und klicke auf **Speichern**.
2. Klicke neben Arbeit auf **Duplizieren** und nenne die Kopie **Besprechung**. Wähle über **Gerät wählen** für **Ausgabe** und **Eingabe** das Headset und sein Mikrofon. Mit **Beibehalten** bleibt das jeweils aktive Mikrofon in Gebrauch.
3. **Speichern** allein wechselt keine Geräte. Öffne Switcher über **Vorschau** und brich mit `Esc` ohne Änderungen ab.
4. Klicke neben Besprechung auf **Anwenden**. Prüfe den Status **Aktiv** und beide Geräte. Nach dem Anruf klickst du neben Arbeit auf **Anwenden**.

## Tastenkürzel

Anfangs sind alle Kürzel deaktiviert. Klicke unter **Einstellungen → Schnellwechsel** auf **Aufnehmen**, drücke Ctrl, Alt oder beide mit einem Buchstaben oder einer Ziffer und klicke auf **Einstellungen speichern**.

- Hast du `Ctrl+Alt+J` gewählt, wechselt kurzes Drücken zum nächsten Profil. Mit `Ctrl+Alt+Shift+J` geht es zurück.
- Halte `Ctrl+Alt` und drücke `J` für die Vorschau. Wähle mit `J` oder den Pfeiltasten. Loslassen oder `Enter` bestätigt. Drücke vor dem Loslassen `Esc`, um abzubrechen.
- Für den direkten Wechsel trägst du unter **Bearbeiten → Direkttaste** etwa `Ctrl+Alt+2` ein und klickst auf **Speichern**.
- Ziehe den Griff links am Profil zum Sortieren. **Feste Reihenfolge** schaltet auf **Zuletzt genutzt** um. Ein Klick auf das Symbol im Infobereich öffnet die Auswahl, ein Doppelklick das Hauptfenster.

## Personalisierung

Wähle unter **Bearbeiten → Profilsymbol** ein Symbol oder **Bild importieren**, dann **Speichern**. Bilder unter **Geräte** ändern sich sofort in allen Profilen mit diesem Gerät.

## Häufige Fragen

- **Falsches Mikrofon im Gespräch?** Nur die normalen Windows-Standardgeräte wechseln. Standardkommunikationsgerät und App-Zuweisungen bleiben erhalten. Wähle in der Konferenz-App den Systemstandard. Manche Apps übernehmen Änderungen erst beim nächsten Gespräch.
- **Offline oder abweichend?** Verfügbare Geräte können trotzdem wechseln. Verbinde das Gerät und klicke auf **Erneut anwenden**. Manuelle Änderungen in Windows bleiben bestehen.
- **Was macht ×?** Standardmäßig bleibt die App im Infobereich aktiv, einschließlich der Kürzel. Zum Beenden rechtsklicken und **AudIoSwitch beenden** wählen.
- **Was passiert beim Start?** Beim normalen Start wird die letzte Auswahl einmal angewendet. **Auswahl aufheben** behält die Geräte bei und verhindert das beim nächsten Start. Für den Autostart aktiviere **Bei Windows-Anmeldung starten** und klicke auf **Einstellungen speichern**.

## Updates und Sicherungen

Beende die App und ersetze nur die EXE. Behalte `AudIoSwitch.toml`, Bilder und weitere Einstellungen. Speichere Änderungen vor **Einstellungen → ZIP exportieren**. Die unverschlüsselte Sicherung enthält Namen, Geräte-IDs und verwendete Bilder. Bewahre sie geschützt auf.

Prüfe unter **Aus ZIP wiederherstellen** die Unterschiede, bevor du die Einstellungen samt Sprache ersetzt. Lokaler Ordner und Autostart bleiben erhalten. Auf einem neuen PC hilft **Geräte → Neu zuordnen** bei fehlenden Geräten. Beide Vorgänge lassen den Ton zunächst unverändert. Prüfe die Zuordnung und klicke auf **Anwenden** oder **Erneut anwenden**.

## Entwicklung und Lizenz

Entwickelt mit Rust, GPUI und Win32. Technische Dokumentation auf traditionellem Chinesisch — [ARCHITECTURE](docs/ARCHITECTURE.md) · [AUDIO](docs/AUDIO.md) · [CONFIGURATION](docs/CONFIGURATION.md) · [UI-UX](docs/UI-UX.md) · [I18N](docs/I18N.md) · [TESTING](docs/TESTING.md) · [VALIDATION](docs/VALIDATION.md) · [RELEASING](docs/RELEASING.md) · [TODO](TODO.md)

Es gilt die [MIT-Lizenz](LICENSE). Für [Tabler Icons v3.34.1](https://github.com/tabler/tabler-icons/tree/v3.34.1) gilt eine [eigene MIT-Lizenz](assets/tabler/LICENSE). Lege bei der Weitergabe beide Lizenzen bei.
