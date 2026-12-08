---
title: "Nettoyage"
description: "Fichiers volumineux ou oubliés, corbeille et caches temporaires, sans suppression définitive."
order: 6
---

## Ce que fait la page

La page Nettoyage aide à récupérer de l'espace :

- lister les fichiers les plus volumineux du dossier personnel ;
- lister les fichiers volumineux qui n'ont plus été utilisés depuis longtemps ;
- envoyer des fichiers ou dossiers à la corbeille (récupérable) ;
- vider les caches de `~/.cache` et la corbeille.

Plume ne supprime jamais définitivement un fichier personnel. Seuls les caches et la corbeille sont réellement vidés, car ce sont justement des données temporaires.

## Comment elle procède

Le backend parcourt le dossier personnel avec `walkdir` et applique un filtre :

- les dossiers cachés (nom commençant par `.`) sont ignorés ;
- les dossiers de dépendances et de compilation sont ignorés : `node_modules`, `vendor`, `venv`, `env`, `__pycache__`, `target`, `dist`, `build`, `site-packages`, `snap` ;
- les liens symboliques ne sont pas suivis ;
- seuls les fichiers sont mesurés.

Un seul parcours alimente plusieurs classements. Pour éviter de stocker tous les chemins, un tas binaire ne garde que les `N` meilleurs candidats. La mémoire reste donc constante même avec des centaines de milliers de fichiers.

### Filtres

| Filtre | Taille minimale | Classement |
| --- | --- | --- |
| Fichiers oubliés | 1 000 000 octets | plus ancienne utilisation d'abord |
| Plus volumineux | 0 | taille décroissante |

La limite demandée est plafonnée à **500** résultats.

Quand l'option « inclure les dossiers » est active, la taille des dossiers des deux premiers niveaux est cumulée. Un dossier apparaît donc avec la somme de tous ses fichiers.

### Corbeille

L'action « mettre à la corbeille » utilise la bibliothèque `trash`, qui respecte la corbeille du système. Plume vérifie auparavant que chaque chemin est bien à l'intérieur du dossier personnel et n'est pas le dossier personnel lui-même.

### Temporaires

`scan_temp` liste :

- chaque élément de `~/.cache` dont la taille dépasse **1 000 000 octets** ;
- la corbeille (`~/.local/share/Trash/files`) si elle n'est pas vide.

`clear_temp` ne peut vider que :

- un sous-dossier de `~/.cache` (jamais `~/.cache` lui-même) ;
- la corbeille, c'est-à-dire ses dossiers `files` et `info`.

## Formules et calculs

Date de dernière utilisation :

```
dernière_utilisation = max(date d'accès, date de modification)
```

Les dates sont exprimées en secondes Unix. Une date illisible ou antérieure à 1970 vaut `0`.

Taille d'un dossier :

```
taille = Σ taille(chaque fichier contenu)
```

Les liens symboliques ne sont pas suivis. Un dossier est classé selon sa taille cumulée, et sa date d'utilisation est la plus récente de ses fichiers.

Choix des meilleurs candidats : pour un classement « plus gros », le pire candidat est le plus petit ; pour « plus ancien », le pire est le plus récent. Il est éliminé dès que le tas est plein.

## Compatibilité système

- Le parcours du dossier personnel et la corbeille existent sur Linux, Windows et macOS via les bibliothèques utilisées.
- Les chemins de temporaires (`~/.cache`, `~/.local/share/Trash`) sont ceux de Linux : sur Windows et macOS, la page peut ne rien trouver à nettoyer dans ces emplacements.
- L'application est conçue en priorité pour Linux ; les mesures de sécurité (interdiction de sortir du dossier personnel) restent actives partout.

## L'essentiel pour débuter

- « Fichiers oubliés » ne veut pas dire « inutiles » : un fichier peut être important même s'il n'a pas été ouvert depuis longtemps.
- La corbeille permet de revenir en arrière. Videz-la seulement quand vous êtes sûr.
- `~/.cache` contient des données que les applications peuvent reconstruire : les vider libère de l'espace sans supprimer vos documents.
- Les dossiers de code (`node_modules`, `target`, etc.) sont volontairement ignorés, car ils sont souvent énormes et recréés automatiquement.

## Détails pour experts

- IPC : `scan_clean(filter, only_files, limit)`, `delete_to_trash(paths)`, `scan_temp()`, `clear_temp(paths)`.
- `scanner::top` construit `Top`, un tas de taille fixe, et classe les dossiers des profondeurs 1 et 2.
- Le filtre `unused` impose `min_size = 1_000_000` ; `largest` impose `0`.
- `delete_to_trash` filtre les chemins hors du dossier personnel avant `trash::delete_all`.
- `clear_temp` compare les chemins à `~/.cache` et à la corbeille, puis vérifie l'appartenance avec `is_inside` avant toute suppression.
- Les opérations bloquantes passent par `crate::shared::blocking`.
