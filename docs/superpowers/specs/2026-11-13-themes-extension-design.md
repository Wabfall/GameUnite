# Thèmes : préparer le moteur aux thèmes riches

Date : 13/11/2026. Branche `themes-idees`. Idées de départ : `docs/themes-idees.md` (Pastel, Néon, Console).

## But

Laisser de la place à des thèmes très différents de Salon (thème clair, néons animés, menus façon console) **sans changer Salon d'un pixel**. Ce chantier ne fait aucun nouveau thème : il ajoute les points d'extension dont ils auront besoin.

Hors périmètre : les dispositions autres que les rangées (XMB, accueil plein écran), les variations selon l'heure ou la saison, les thèmes Pastel, Néon et Console eux-mêmes.

## Principe

Un seul format de thème, celui d'aujourd'hui (spec §10.2), enrichi de champs **facultatifs**. Un champ absent prend la valeur qui reproduit Salon tel qu'il est. Un `theme.json` existant reste valide et s'affiche à l'identique. Pas de numéro de version de format.

Un thème reste fait de données (`theme.json`), de CSS (`theme.css`) et de fichiers (polices, sons, images, vidéos) : jamais de JavaScript.

## 1. Nouveaux champs de `theme.json`

Dans `crates/gu-app/src/themes.rs` (`Theme`, `#[serde(default)]`), validés par `check()` (refus `theme_invalid:<champ>`, thème remplacé par Salon avec un avertissement, comme aujourd'hui).

| Champ | Type | Défaut (= Salon) | Rôle |
|---|---|---|---|
| `layout` | chaîne | `"rows"` | Disposition de l'accueil. Seule valeur acceptée pour l'instant : `rows`. |
| `focus.scale` | % (100 à 130) | 110 | Agrandissement de la tuile sélectionnée. |
| `focus.tilt` | booléen | `true` | Inclinaison 3D qui suit le déplacement. |
| `focus.bounce` | booléen | `false` | Petit rebond à la sélection. |
| `focus.glow` | couleur ou `null` | `null` | Lueur autour de la tuile sélectionnée. |
| `focus.glowSize` | px (0 à 60) | 0 | Taille de la lueur. |
| `focus.outline` | px (0 à 8) | 0 | Contour de la tuile sélectionnée (couleur `accent`). |
| `focus.shadow` | 0 à 1 | 0,6 | Opacité de l'ombre portée de la tuile sélectionnée. |
| `backdrop.lift` | 0 à 1 | 0 | Éclaircit le fond (voile clair), pour les thèmes clairs ; `dim` continue d'assombrir. |
| `backdrop.layer` | objet ou `null` | `null` | Calque fourni par le thème (voir ci-dessous). |
| `textOnImage` | `"light"`, `"dark"`, `"auto"` | `"light"` | Couleur des textes posés sur une image (titre, méta). `auto` : choisie selon la luminosité moyenne de l'image. |
| `sounds` | objet | `{}` | Un fichier par son d'interface ; un son absent garde le son synthétisé actuel. |
| `accents` | objet | `{}` | Couleur d'accent par système (`"snes": "#7b5cff"`), appliquée sur les pages et tuiles de ce système. |
| `preview` | fichier ou `null` | `null` | Image d'aperçu affichée dans le choix du thème. |

`backdrop.layer` :
- `file` : image (png, jpg, webp) ou vidéo en boucle, muette (webm, mp4) du dossier du thème ;
- `place` : `"under"` (sous l'image du jeu, visible là où elle est transparente ou atténuée), `"over"` (par-dessus, avec `opacity`), `"replace"` (à la place de l'image du jeu) ;
- `opacity` : 0 à 1 (défaut 1).

`sounds` : clés `move`, `accept`, `back`, `tab`, `bump`, `open`, `toggle`, `launch`, `error` (les sons de `ui/src/lib/sfx.ts`), valeur = fichier du thème (ogg, wav, mp3). Clé inconnue : refus.

## 2. Variables CSS et attributs

`css_vars()` ajoute, toujours présentes, avec les valeurs de Salon par défaut : `--focus-scale`, `--focus-tilt` (1 ou 0), `--focus-glow`, `--focus-glow-size`, `--focus-outline`, `--focus-shadow`, `--bg-lift`, `--on-image`.

`ui/src/styles/salon.css` remplace ses valeurs en dur correspondantes (`scale(1.1)` du `.tile.f`, ombre `rgba(0,0,0,.6)`, etc.) par ces variables. Avec les défauts, le CSS calculé est identique à aujourd'hui. Les autres éléments focalisables (`.tab.f`, `.btn.f`, `.chipb.f`, `.key.f`) ne changent pas : seul le focus des tuiles et jaquettes est réglable.

`body` reçoit des attributs que `theme.css` peut viser :
- `data-theme="<id>"`, `data-layout="rows"` ;
- `data-view="<vue>"` (home, game, system, collection, settings…) ;
- `data-system="<id>"` sur une page de système ou la fiche d'un jeu.

La couleur de `accents` du système courant remplace `--accent` (et `--on-accent`, calculé par `textOn`) le temps de la page concernée.

## 3. Interface

- **Dispositions** : le contenu de `ui/src/views/Home.svelte` qui dessine les rangées part dans `ui/src/layouts/Rows.svelte`. `ui/src/layouts/index.ts` associe `layout` → composant (`rows` seulement). `Home.svelte` garde l'état (rangées chargées, focus, raccourcis) et affiche le composant choisi. Une future disposition = un composant de plus et une valeur acceptée de plus dans `check()`.
- **Fond** : `ui/src/components/Stage.svelte` ajoute le calque du thème (`under`/`over`/`replace`) et le voile `--bg-lift`. En animations réduites, une vidéo de calque est remplacée par sa première image (ou n'est pas lue si le thème ne fournit qu'une vidéo : seul le fond du jeu reste).
- **Sons** : `ui/src/lib/sfx.ts` charge et décode les fichiers du thème actif (Web Audio, même volume maître et même compresseur) ; un son non chargé ou en échec retombe sur le son synthétisé. Changer de thème recharge les sons.
- **Texte sur image** : `textOnImage` règle `--on-image` ; en `auto`, la luminosité est calculée sur une miniature de l'image de fond (canvas 16×16) à chaque changement de fond.
- **Rebond et lueur** : définis dans `salon.css` mais coupés par la classe `reduced` existante.
- **Aperçu** : le choix du thème dans Réglages › Thème affiche `preview` s'il existe.

## 4. Fichiers et sécurité

- Sons, calque et aperçu suivent les règles des polices : nom de fichier simple dans le dossier du thème (`safe_file`), présent sur le disque, extension dans la liste autorisée, servis par `gu://localhost/theme/<fichier>` (déjà limité au dossier du thème actif, `src-tauri/src/protocol.rs`), avec le type MIME correspondant.
- Tailles maximales : son 1 Mo, image 8 Mo, vidéo 64 Mo. Au-delà : refus `theme_invalid:<champ>`.
- « Dupliquer » copie aussi ces fichiers (aujourd'hui : `theme.css` et polices seulement).

## 5. Garantie « Salon inchangé »

1. **Captures de référence** : avant toute autre modification, ajout de tests Playwright (`e2e/`) qui photographient Salon sur l'accueil, la fiche d'un jeu, une page de système et les réglages (`toHaveScreenshot`, animations et vidéos coupées), et enregistrement des images de référence. Après le chantier, ces tests passent sans mise à jour des références.
2. **Rust** : test que `css_vars(salon())` contient toutes les variables d'avant, mêmes valeurs, et les nouvelles avec leurs défauts ; test que `themes/salon/theme.json` n'a pas changé.
3. **Thème d'essai** (`tests/fixtures/themes/essai/`) qui utilise tous les nouveaux champs : tests Rust de validation (valeurs hors bornes, fichiers absents, clés inconnues) et test e2e qui vérifie que le focus, le calque, le voile, l'accent par système et un son de thème ont bien un effet.

## 6. Documentation

`docs/themes.md` : guide pour faire un thème (dossier, tous les champs avec bornes et défauts, variables CSS, attributs `data-*`, formats et tailles des fichiers, ce qu'on ne peut pas faire). La spec §10.2 de `docs/design.md` renvoie vers lui.

## Erreurs

Inchangé : un thème invalide est signalé dans Réglages › Thème et remplacé par Salon. Un fichier de son ou de calque qui échoue au chargement (présent mais illisible) n'invalide pas le thème : le son synthétisé ou le fond du jeu seul est utilisé, et l'erreur est écrite dans le journal.
