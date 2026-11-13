# Idées de thèmes

Carnet d'idées, sans maquettes. Rien n'est décidé : on note, on trie plus tard.

Rappel de ce que le moteur sait faire aujourd'hui (`themes/<nom>/theme.json`, spec §10.2) : couleurs (fond, surface, verre + opacité, texte, accent, favori), deux polices embarquées (titres, texte), tailles (tuile, jaquette, système), formes par type de rangée, arrondi des coins, flou et assombrissement du fond, ancrage des rangées, vidéos oui/non, animations normales/réduites, et un `theme.css` libre pour le reste. Ce qui manque au moteur pour un thème est noté en fin de chaque fiche (« Il faudrait »).

## Salon (existant)

Le classique, façon Apple TV : sombre, verre dépoli, accent blanc, fond = l'image du jeu floutée. Sert de référence et de thème de secours.

## Pastel

Ambiance : douce, lumineuse, cosy. Un salon un dimanche matin. Pensé pour Animal Crossing, Kirby, Pokémon, Yoshi.

- Fond clair (crème, lavande très pâle), pas de noir. Premier thème clair : vérifier la lisibilité des textes posés sur les images.
- Couleurs : rose poudré, menthe, pêche, bleu ciel, lilas ; une couleur d'accent par système ou par collection ?
- Verre : dépoli laiteux plutôt que fumé ; fond du jeu flouté et fortement éclairci au lieu d'assombri.
- Formes : coins très arrondis, tuiles « bonbon », ombres colorées douces plutôt que noires.
- Police : ronde et grasse pour les titres (type Nunito / Baloo / Fredoka, à embarquer), texte simple.
- Mouvement : petits rebonds à la sélection, focus qui « gonfle » légèrement.
- Détails : motifs discrets en fond (pois, nuages), favori en cœur.
- Il faudrait : un réglage « éclaircir » du fond (aujourd'hui `dim` ne fait qu'assombrir) ; couleur de texte sur image automatique (clair/sombre selon l'image).

## Néon (rétrofuturiste, esprit années 80)

Ambiance : nuit tropicale, VHS, synthwave, violence colorée à la Hotline Miami. S'inspirer de l'esthétique, pas copier un jeu (ni logo, ni police, ni visuel de Hotline Miami).

- Fond très sombre violet-noir, grille en perspective ou soleil rayé à l'horizon.
- Couleurs : magenta, cyan, jaune acide, orange ; accent qui change lentement de teinte.
- Néons : contours lumineux (glow) sur la tuile sélectionnée, texte en lueur, léger scintillement.
- Effets : aberration chromatique sur le focus, scanlines / grain VHS discrets, petites secousses de caméra à la validation.
- Police : capitales géométriques grasses, italique penché ; titres qui glissent en biais.
- Formes : coins vifs (arrondi 0), tuiles inclinées de quelques degrés ?
- Sons : bips synthétiques, « whoosh » de cassette.
- Accessibilité : tous les effets (scintillement, secousses, aberration) coupés en animations réduites ; éviter le clignotement rapide.
- Il faudrait : des sons d'interface par thème ; un fond animé (shader ou vidéo en boucle fournie par le thème) ; les variables de focus (glow, couleur, épaisseur) exposées au thème plutôt que tout en CSS.

## Console (esprit PlayStation)

Ambiance : menu de console de salon, sobre et « matériel ». Évoquer l'esprit des menus de console (XMB, accueil PS5), sans reprendre logos, icônes, sons ni marques de Sony.

- Variante « XMB » : barre horizontale de catégories (systèmes) croisée par une liste verticale de jeux ; fond de vagues lumineuses lentes dont la couleur suit l'heure ou le mois.
- Variante « accueil moderne » : grande image du jeu en plein écran, rangée de petites icônes carrées en haut, gros bouton « Jouer », informations en bas à gauche.
- Couleurs : bleu nuit dégradé, blanc, accent bleu clair ; reflets fins.
- Police : fine, géométrique, beaucoup d'espace entre les lettres.
- Mouvement : transitions lentes et fluides, fond qui respire.
- Sons : petits clics doux et graves.
- Il faudrait : pouvoir changer la disposition (une liste verticale croisée avec une barre horizontale n'est pas une rangée de tuiles) : des mises en page choisies par le thème, pas seulement des couleurs ; fond animé et couleur selon l'heure.

## Autres pistes (en vrac)

- **Cartouche / Game Boy** : vert 4 teintes, pixels, police bitmap.
- **Arcade CRT** : cadre de borne, courbure d'écran, attract mode.
- **Magazine** : mise en page éditoriale, grandes typos, jaquettes comme des couvertures.
- **Saisons** : le thème change avec le calendrier (neige en décembre…).
- **Par système** : chaque console a sa couleur et ses textures dans un même thème.

## Ce que ces thèmes demandent au moteur (à trier)

1. Sons d'interface fournis par le thème (navigation, validation, retour, lancement).
2. Fond animé fourni par le thème (vidéo en boucle, ou shader), au-dessus ou à la place de l'image du jeu.
3. Fond éclairci (thèmes clairs) et couleur du texte adaptée à l'image.
4. Style du focus exposé (lueur, couleur, épaisseur, échelle, rebond).
5. Mises en page alternatives choisies par le thème (rangées, XMB, accueil plein écran).
6. Couleur d'accent par système / collection, et variation selon l'heure ou la date.
7. Un mode « effets réduits » qui coupe proprement tout ce qui clignote ou bouge.
8. Aperçu des thèmes dans les réglages (vignette fournie par le thème).
