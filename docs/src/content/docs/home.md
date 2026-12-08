---
title: "Accueil"
description: "Vue d'ensemble de la machine : mémoire, disque, températures, applications gourmandes et fichiers oubliés."
order: 1
---

## Ce que fait la page

L'accueil rassemble les indicateurs essentiels de la machine :

- la mémoire vive et l'espace d'échange (swap) utilisés ;
- l'occupation du disque qui contient le dossier personnel ;
- les températures du processeur, du GPU et, quand un capteur existe, de la mémoire ;
- les cinq applications qui consomment le plus de mémoire ;
- les plus gros fichiers du dossier personnel et les fichiers volumineux qui ne sont plus ouverts.

Le relevé est actualisé en continu, même lorsque la page n'est pas affichée. À l'ouverture, les chiffres sont donc déjà prêts.

## Comment elle procède

Le backend Rust interroge `sysinfo`, une bibliothèque qui lit les informations système de chaque plateforme :

| Information | Source principale |
| --- | --- |
| Mémoire et swap | API système de `sysinfo` |
| Disque du dossier personnel | `sysinfo::Disks`, point de montage le plus spécifique |
| Températures | capteurs `hwmon` sous Linux, API système ailleurs |
| Applications gourmandes | liste des processus de `sysinfo` |
| Fichiers | parcours de `~` avec `walkdir` |

Les processus portant le même nom sont regroupés : un navigateur à vingt sous-processus apparaît comme une seule application.

Le parcours du dossier personnel est coûteux. Il n'est lancé qu'une fois, environ 2,5 secondes après le démarrage, puis conservé en mémoire. Le bouton d'actualisation force un nouveau scan.

### Mémoire réelle des applications

Trier puis additionner la mémoire résidente (RSS) compte plusieurs fois les pages partagées entre processus. Plume mesure donc une mémoire plus juste pour les candidats les plus lourds :

- **Linux** : `Pss` de `/proc/<pid>/smaps_rollup` ;
- **Windows** : `PrivateWorkingSetSize`, la colonne « Mémoire » du Gestionnaire des tâches ;
- **macOS** : `ri_phys_footprint`, la colonne « Mémoire » du Moniteur d'activité.

La lecture de `smaps_rollup` est chère. Plume limite le budget à **40 lectures PSS par relevé**. Les processus les plus gros sont mesurés en premier ; les autres retombent sur leur RSS.

### Températures

Chaque capteur est classé d'après son libellé :

- CPU : `cpu`, `core`, `package`, `tctl`, `tdie`, `k10temp`, `coretemp` ;
- GPU : `amdgpu`, `nouveau`, `nvidia`, `gpu` ;
- RAM : `spd`, `jc42`, `dimm`, `ram`.

Si aucun capteur GPU n'existe, `nvidia-smi` est essayé en secours. Le résultat est conservé **30 secondes** pour éviter de lancer un processus à chaque relevé.

## Formules et calculs

Les tailles de mémoire sont converties en gibioctets :

```
Go = octets / 1024³
```

La température affichée est la moyenne des capteurs valides :

```
moyenne = Σ(températures valides) / nombre de capteurs
```

Une température est ignorée si elle n'est pas finie ou si elle sort de l'intervalle `]0 ; 125[` degrés.

Pour les fichiers, la date de dernière utilisation est :

```
dernière_utilisation = max(date d'accès, date de modification)
```

Les cinq fichiers les plus lourds et les cinq fichiers de plus de **5 000 000 octets** les moins récemment utilisés sont retenus. Le parcours utilise un tas binaire de taille fixe : la mémoire reste constante même avec des centaines de milliers de fichiers.

## Compatibilité système

La page fonctionne sur Linux, Windows et macOS grâce à `sysinfo`. Certaines mesures sont spécifiques :

- les capteurs `hwmon` et la mémoire PSS sont Linux ;
- Windows et macOS utilisent leurs API natives pour la mémoire réelle ;
- `nvidia-smi` est facultatif ;
- l'ouverture d'un dossier utilise `xdg-open`, `explorer` ou `open` selon le système.

Sous Linux, les dossiers cachés et les dossiers de dépendances (`node_modules`, `target`, `dist`, `vendor`, `venv`, etc.) sont ignorés pendant le scan.

## L'essentiel pour débuter

- La jauge de mémoire ne compte pas la même chose que la somme naïve des applications : les pages partagées ne sont comptées qu'une fois.
- Un capteur absent n'est pas une erreur : beaucoup de machines n'ont pas de sonde de température pour la RAM.
- Les listes « plus gros fichiers » et « fichiers oubliés » ne parcourent pas les dossiers cachés, pour éviter les caches et les données techniques.
- Rien n'est supprimé depuis cette page : elle observe, elle ne nettoie pas.

## Détails pour experts

- État partagé : `HomeState` conserve `System`, `Components`, `Disks`, la température GPU et son horodatage.
- Les relevés sont exécutés dans `spawn_blocking` via `crate::shared::blocking`.
- `system_stats` rafraîchit uniquement la mémoire des processus (`ProcessRefreshKind::new().with_memory()`) pour alléger le cycle.
- Le disque choisi est celui dont le point de montage est le plus long et qui préfixe le dossier personnel.
- Les commandes IPC sont `system_stats`, `home_highlights` et `reveal`.
- `reveal` refuse tout chemin hors du dossier personnel après résolution des liens symboliques.
