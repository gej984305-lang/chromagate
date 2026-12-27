# ChromaGate

[English](README.md) | [Русский](README.ru.md) | [Deutsch](README.de.md) | [Español](README.es.md) | Français | [Polski](README.pl.md) | [Português](README.pt.md) | [Türkçe](README.tr.md)

ChromaGate est une application Windows qui modifie la couleur et le gamma de votre moniteur pour un jeu ou un programme donné. Quand vous passez sur le jeu, son préréglage s'active. Quand vous le quittez, votre couleur précédente revient.

L'interface prend en charge le russe, l'anglais, l'allemand, l'espagnol, le français, le polonais, le portugais et le turc. Elle choisit automatiquement la langue de Windows au premier lancement, et vous pouvez la changer dans l'onglet "Avancé".

## Ce qu'elle fait

- Enregistre des préréglages pour chaque jeu : température de couleur, luminosité, teinte, contraste, saturation et gamma.
- Active un préréglage lorsque la fenêtre du jeu est au premier plan, sur le moniteur où elle se trouve.
- Repère la fenêtre par nom `.exe`, titre (complet ou partiel) ou expression régulière. Un préréglage peut avoir sa propre application.
- Change de préréglage avec des touches, des combinaisons ou des boutons de souris.
- Affiche la couleur normale tant que la touche de comparaison est maintenue.
- Affiche un aperçu approximatif en direct à partir d'une image de la fenêtre du programme.
- Exporte et importe les préréglages et profils en JSON, et les profils sous forme de codes texte `CG2:`.
- Fonctionne dans la zone de notification et peut démarrer avec Windows.
- Permet de laisser certains moniteurs inchangés.

## Cartes graphiques prises en charge

| Réglage | AMD | NVIDIA | Autres |
| --- | --- | --- | --- |
| Saturation, teinte | Pilote (ADL) | Pilote (NvAPI) | Indisponible |
| Luminosité, contraste, température | Pilote (ADL) | Rampe gamma | Rampe gamma |
| Gamma | Rampe gamma | Rampe gamma | Rampe gamma |

Les fonctions NvAPI pour la saturation et la teinte ne sont pas documentées par NVIDIA, une mise à jour de pilote peut donc les casser.

Sur un PC avec le pilote AMD chargé, un moniteur branché sur une carte d'un troisième fabricant ne reçoit que le gamma.

## Installation

Il faut Windows 10 64 bits ou plus récent.

1. Téléchargez `chromagate.exe` depuis la page [Releases](../../releases).
2. Placez-le dans un dossier accessible en écriture, par exemple `D:\Apps\ChromaGate`. L'application enregistre ses paramètres à côté de l'`.exe`, évitez donc `Program Files`.
3. Lancez-le.

L'`.exe` n'est pas signé numériquement, Windows SmartScreen peut donc afficher un avertissement la première fois.

## Premiers pas

1. Dans l'onglet "Mes jeux", cliquez sur "Ajouter un jeu" et choisissez un programme en cours d'exécution ou un fichier `.exe`.
2. Deux préréglages sont créés, "Normal" et "Lumineux". F8 bascule entre les deux.
3. Cliquez sur un préréglage et déplacez les curseurs. Les changements s'appliquent et s'enregistrent aussitôt.

Pour couper la correction couleur, cliquez sur "Désactiver couleur" en haut ou dans le menu de la zone de notification.

Fermer la fenêtre envoie ChromaGate dans la zone de notification. Pour quitter, faites un clic droit sur l'icône et choisissez "Quitter".

## Si Windows refuse un gamma élevé

Windows limite l'amplitude de la rampe gamma. L'onglet "Avancé" propose un bouton pour lever cette limite. Il demande les droits administrateur, règle `HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\ICM\GdiICMGammaRange` à `256` et prend effet après redémarrage.

Pour annuler, supprimez cette valeur du registre et redémarrez le PC.

## Fichiers créés par l'application

| Fichier | Contenu |
| --- | --- |
| `config.json` | Vos jeux, préréglages et paramètres |
| `originals.json` | La couleur de chaque moniteur avant modification par ChromaGate |
| `config.json.bak`, `originals.json.bak` | Copie d'un fichier que l'app n'a pas pu lire |
| `config.before-import-*.json` | Paramètres sauvegardés avant un import complet |
| `crash.log` | Détails des plantages |

Si l'application ou le PC plante alors qu'un préréglage est actif, relancez ChromaGate et cliquez sur "Désactiver couleur" pour rétablir la couleur enregistrée.

## Jeux et anti-triche

ChromaGate n'injecte pas de code dans les jeux et ne lit pas leur mémoire. La couleur passe par le pilote graphique et Windows. L'application vérifie quelle fenêtre est active, demande à Windows le nom de fichier du processus et lit le clavier et la souris pour vos raccourcis. Pour l'aperçu, elle capture la fenêtre du programme uniquement tant que ChromaGate est active.

Aucun éditeur d'anti-triche ne l'a approuvée. Vérifiez les règles de votre jeu et utilisez-la à vos risques et périls.

## Compiler depuis les sources

Installez [Rust](https://rustup.rs) avec la chaîne MSVC, puis lancez :

```bat
cargo test
cargo build --release
```

Le fichier produit est `target\release\chromagate.exe`. `build.bat` le compile et le copie dans le dossier du projet.

## Crédits

L'interface utilise [egui](https://github.com/emilk/egui). Les identifiants de fonctions NVIDIA viennent de [NvAPIWrapper](https://github.com/falahati/NvAPIWrapper).

## Licence

[MIT](LICENSE)
