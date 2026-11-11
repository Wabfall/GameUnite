# Maquettes

## `ecrans-v1.html`

Planche des 12 écrans de la v1 (accueil, fiche, liste filtrée et saut par lettre, menu rapide, réglages, éditeur d'accueil, écran de veille, modes et code, éditeur de fiche, scraper, erreur de lancement, retour de partie). Illustrations neutres en dégradés. S'ouvre directement dans un navigateur.

## `prototype/`

Prototype interactif validé le 11/11/2026 (accueil, consoles, collections, favoris, recherche, fiche, aperçus vidéo, manette et clavier). Le dépôt ne contient que le code : les données (fiches, jaquettes, vidéos) viennent d'une installation ES-DE et ne sont pas versionnées (droits des éditeurs).

Pour le régénérer sur un poste qui a ES-DE (chemin de l'installation en tête de `generer_donnees.py`) :

```
python generer_donnees.py sortie           # sélection de jeux, images en paquets WebP, sortie/data.json
python generer_videos.py sortie            # extraits vidéo de 15 s (ffmpeg), budget 150 Mo
python -c "t=open('salon.template.html',encoding='utf-8').read(); d=open('sortie/data.json',encoding='utf-8').read().replace('</','<\\/'); open('sortie/index.html','w',encoding='utf-8').write(t.replace('__DATA__',d))"
```

Puis servir `sortie/` par HTTP (`python -m http.server -d sortie`) : la page charge ses paquets `bin/*.webp` et `vid/*.mp4` en relatif.

Ce code est une maquette : la vraie interface (`ui/`) reprend son moteur de focus, ses vues et son thème, réécrits en Svelte et branchés sur le cœur Rust.
