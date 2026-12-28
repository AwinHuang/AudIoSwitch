# AudIoSwitch

[English](README.md) · [繁體中文](README.zh-TW.md) · [日本語](README.ja.md) · [Deutsch](README.de.md) · **Français** · [Español](README.es.md)

**Plusieurs appareils, un seul raccourci pour changer de profil.**

Des enceintes au bureau, un casque en réunion et un micro dédié pour jouer ? Enregistrez chaque paire de sortie et d’entrée par défaut de Windows dans un profil. Comme avec `Alt+Tab`, maintenez les touches pour voir les profils, puis relâchez pour appliquer. Pour un film, envoyez le son au téléviseur sans changer de micro.

[**Télécharger le ZIP portable pour Windows x64**](https://github.com/AwinHuang/AudIoSwitch/releases/latest) · Dans **Assets**, choisissez le fichier qui se termine par `-windows-x64.zip`.

![Switcher présente les profils Travail, Réunion, Jeu et Film](docs/assets/readme/fr/switcher-light.png)

Le profil « Travail » est actif. Relâchez les touches pour passer à « Réunion », encadré en turquoise. Les appareils sont simulés.

[Thème sombre](docs/assets/readme/fr/switcher-dark.png) · [Profils](docs/assets/readme/fr/profiles.png) · [Modifier un profil](docs/assets/readme/fr/editor.png)

<details>
<summary>Voir le passage de Travail à Jeu et le retour à Travail (GIF)</summary>

![Après un aperçu de Réunion, le profil Jeu est sélectionné puis appliqué. Le défilement en sens inverse permet de revenir à Travail.](docs/assets/readme/fr/switcher.gif)

</details>

[Installation](#installation) · [Premier changement](#premier-changement) · [Raccourcis](#raccourcis) · [Personnalisation](#personnalisation) · [Questions fréquentes](#questions-fréquentes) · [Mise à jour et sauvegarde](#mise-à-jour-et-sauvegarde) · [Développement et licence](#développement-et-licence)

## Installation

Testé sous Windows 11 x64. Certaines configurations matérielles restent à vérifier. Extrayez le ZIP des [versions publiées](https://github.com/AwinHuang/AudIoSwitch/releases) dans un dossier accessible en écriture et lancez `AudIoSwitch.exe`. Par défaut, les paramètres sont enregistrés à côté de l’EXE. Vérifiez la somme SHA-256 avec le fichier `.zip.sha256` correspondant. **Source code (zip)** et **Code → Download ZIP** contiennent uniquement les sources.

**Changer de langue** — Dans **Paramètres → Général → Langue d’affichage**, choisissez une langue ou **Langue du système**, puis cliquez sur **Enregistrer les paramètres**. Le changement est immédiat. Les six langues fonctionnent hors ligne.

### Compilation à partir des sources

Installez Visual Studio Build Tools avec **Développement Desktop en C++**, MSVC et le SDK Windows, puis la chaîne Rust MSVC via [rustup](https://rustup.rs/). Clonez ou extrayez le projet. Dans PowerShell, exécutez `cargo build --release --locked` dans le dossier de `Cargo.toml`. Copiez `target\release\AudIoSwitch.exe` dans un autre dossier accessible en écriture avant de le lancer pour préserver les paramètres lors de `cargo clean`.

## Premier changement

1. Avec les enceintes et le micro USB actifs, cliquez sur **Profils → Créer avec les appareils actuels**. Nommez le profil **Travail**, vérifiez les appareils et cliquez sur **Enregistrer**.
2. Cliquez sur **Dupliquer** à côté de Travail. Nommez la copie **Réunion**. Cliquez sur **Choisir** pour la **Sortie** puis pour l’**Entrée** et sélectionnez le casque et son micro. Pour garder le micro actif, sélectionnez **Conserver** en entrée.
3. **Enregistrer** ne change aucun appareil. Cliquez sur **Aperçu** puis sur `Esc` pour fermer Switcher sans changer le son.
4. Cliquez sur **Appliquer** à côté de Réunion. Vérifiez la mention **Appliqué** et les deux appareils. Après l’appel, cliquez sur **Appliquer** à côté de Travail.

## Raccourcis

Les raccourcis sont désactivés par défaut. Dans **Paramètres → Bascule rapide**, cliquez sur **Capturer**, appuyez sur Ctrl, Alt ou les deux avec une lettre ou un chiffre, puis sur **Enregistrer les paramètres**.

- Si vous avez enregistré `Ctrl+Alt+J`, appuyez brièvement pour avancer ou utilisez `Ctrl+Alt+Shift+J` pour revenir en arrière.
- Maintenez `Ctrl+Alt` et appuyez sur `J` pour voir les profils. Naviguez avec `J` ou les flèches. Relâchez les touches ou appuyez sur `Enter` pour appliquer. Pour annuler, appuyez sur `Esc` avant de relâcher.
- Pour accéder directement à un profil, saisissez par exemple `Ctrl+Alt+2` dans **Modifier → Raccourci dédié**, puis cliquez sur **Enregistrer**.
- Faites glisser la poignée gauche pour réorganiser les profils. Cliquez sur **Ordre fixe** pour passer à **Plus récents**. Un clic sur l’icône de notification permet de choisir un profil, un double-clic rouvre la fenêtre.

## Personnalisation

Dans **Modifier → Icône du profil**, choisissez une icône ou **Importer une image**, puis **Enregistrer**. Une image modifiée dans **Appareils** est immédiatement actualisée dans tous les profils concernés.

## Questions fréquentes

- **Toujours le mauvais micro ?** Seuls les appareils par défaut ordinaires de Windows changent. Le périphérique de communication par défaut et les choix propres à chaque application restent inchangés. Sélectionnez le réglage système dans votre logiciel de réunion. Le changement en cours d’appel dépend du logiciel.
- **Appareil hors ligne ou écart ?** Les appareils disponibles peuvent changer. Reconnectez l’appareil puis cliquez sur **Réappliquer**. Les changements manuels dans Windows sont conservés.
- **Que fait × ?** Par défaut, la fenêtre disparaît et les raccourcis restent actifs. Pour quitter, faites un clic droit sur l’icône de notification et choisissez **Quitter AudIoSwitch**.
- **Au démarrage ?** La dernière sélection est appliquée une fois au démarrage normal. **Désélectionner** garde les appareils actuels et empêche cette action au prochain démarrage. Pour un lancement automatique, activez **Démarrer à l’ouverture de session Windows**, puis cliquez sur **Enregistrer les paramètres**.

## Mise à jour et sauvegarde

Quittez et remplacez uniquement l’EXE. Conservez `AudIoSwitch.toml`, les images et les paramètres. Enregistrez les modifications avant **Paramètres → Exporter en ZIP**. Protégez cette archive non chiffrée qui contient les noms, les ID des appareils et les images utilisées.

Avec **Restaurer depuis un ZIP**, vérifiez les différences avant de remplacer les paramètres, langue comprise. Le dossier local et le démarrage automatique sont conservés. Sur un autre PC, utilisez **Appareils → Réaffecter** pour les appareils manquants. Ces opérations laissent le son inchangé. Vérifiez puis cliquez sur **Appliquer** ou **Réappliquer**.

## Développement et licence

Réalisé avec Rust, GPUI et Win32. Documentation technique en chinois traditionnel — [ARCHITECTURE](docs/ARCHITECTURE.md) · [AUDIO](docs/AUDIO.md) · [CONFIGURATION](docs/CONFIGURATION.md) · [UI-UX](docs/UI-UX.md) · [I18N](docs/I18N.md) · [TESTING](docs/TESTING.md) · [VALIDATION](docs/VALIDATION.md) · [RELEASING](docs/RELEASING.md) · [TODO](TODO.md)

Le logiciel est sous [licence MIT](LICENSE). Les [Tabler Icons v3.34.1](https://github.com/tabler/tabler-icons/tree/v3.34.1) ont une [licence MIT distincte](assets/tabler/LICENSE). Joignez les deux licences à toute redistribution.
