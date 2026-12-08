---
title: "Réglages"
description: "Apparence, langue, rafraîchissement, barre latérale, permissions et préférences enregistrées localement."
order: 12
---

## Ce que fait la page

La page Réglages rassemble les préférences de Plume :

- langue de l'interface et police ;
- thème clair, sombre ou automatique, avec des couleurs personnalisables ;
- taille du texte, coins arrondis ou non, bibliothèque d'icônes ;
- intervalle de rafraîchissement des données en direct ;
- largeur de la barre latérale, ordre et masquage des pages ;
- barre de titre personnalisée ou barre système ;
- méthode de calcul de la mémoire des processus ;
- délai entre deux diagnostics ;
- permissions accordées aux pages.

Tous les réglages restent sur la machine. Aucun compte, aucun serveur.

## Comment elle procède

Les préférences sont stockées dans le stockage local de la fenêtre, sous la clé :

```
plume.settings.v1
```

Au démarrage, `load()` lit ce JSON, applique des valeurs par défaut pour les champs absents ou invalides, puis borne les valeurs numériques. Chaque modification met à jour l'état React, ce qui réapplique le thème et enregistre immédiatement la nouvelle valeur.

Le thème est traduit en variables CSS sur la racine du document :

```
--base       couleur de fond
--ink        couleur du texte
--font       pile de polices
--font-size  taille de base
```

Le mode sombre suit `prefers-color-scheme` tant que le thème est réglé sur « système » ; un écouteur réagit aux changements du système d'exploitation. L'icône de l'application est synchronisée avec le thème.

### Langue et textes

Deux langues sont disponibles : français et anglais. La langue est détectée au premier lancement d'après le navigateur, puis conservée. Les textes sont chargés avec `i18next`.

### Ordre et visibilité des pages

`pageOrder` contient les identifiants de pages dans l'ordre choisi. Un tableau vide signifie « ordre du registre ». `hiddenPages` liste les pages retirées de la barre latérale. Par défaut, Configuration et Démarrage sont masquées : elles restent accessibles par la recherche et les réglages.

### Barre de titre

Le choix « personnalisée » ou « native » ne peut pas être appliqué à chaud : les décorations de fenêtre sont fixées à sa création. Plume enregistre le choix, prévient Rust, puis redémarre l'application.

### Permissions

Quatre permissions contrôlent les actions sensibles :

| Permission | Effet |
| --- | --- |
| `scanHome` | lire les fichiers du dossier personnel |
| `deleteFiles` | envoyer des fichiers à la corbeille |
| `systemChanges` | mises à jour et suppression de paquets, avec mot de passe |
| `internetAccess` | accès réseau pour les mises à jour |

Une permission désactivée masque ou désactive les boutons correspondants dans les pages concernées.

## Formules et calculs

Les valeurs numériques sont bornées à la lecture :

```taille_texte     = valeur saisie
largeur_sidebar  = min(360, max(64, arrondi(valeur)))
rafraîchissement = min(60 000, max(500, arrondi(valeur_ms)))
délai_diagnostic = min(720, max(0, arrondi(valeur_heures)))
```

Le délai de diagnostic est exprimé en heures, avec **0** pour « aucun délai » et **720** (30 jours) au maximum.

Les couleurs sont stockées sous forme de triplets RGB, par exemple :

```
fond clair   = [243, 237, 227]
texte clair  = [58, 54, 47]
fond sombre  = [34, 36, 38]
texte sombre = [232, 229, 222]
```

Elles sont ensuite écrites en `rgb(r, g, b)` dans les variables CSS.

## Compatibilité système

- Les réglages et le stockage local existent sur Linux, Windows et macOS.
- La détection de la langue s'appuie sur la langue du système ou du navigateur intégré.
- La barre de titre personnalisée dépend des capacités de la fenêtre Tauri ; un redémarrage est nécessaire pour changer de mode.
- Les méthodes de mémoire « privée » et « PSS » ne sont proposées que sous Linux ; ailleurs, seule la RSS est disponible.

## L'essentiel pour débuter

- « Réinitialiser » ramène tous les réglages aux valeurs par défaut et reprend la langue du système.
- Choisir une police ou une taille différente ne change pas la mise en page des pages, seulement le texte.
- Masquer une page ne la supprime pas : elle réapparaît si vous la réactivez.
- Désactiver une permission est un bon moyen de tester Plume sans risque : les actions correspondantes deviennent inaccessibles.
- Les réglages sont propres à la fenêtre : effacer les données du site ou réinstaller l'application les remet à zéro.

## Détails pour experts

- Types et valeurs par défaut : `src/core/settings/store.ts` (`Settings`, `DEFAULTS`, `load`, `save`).
- `DEFAULTS` : thème `system`, police `system`, taille `15`, rafraîchissement `1000 ms`, barre latérale `210 px`, délai diagnostic `5 h`, icônes `sketchy`, mémoire `rss`.
- `SUPPORTED_MEMORY_METHODS` filtre les méthodes proposées d'après `navigator.userAgent`.
- `applyTheme` écrit `data-theme` et `data-shell` sur `<html>` ; `resolveDark` gère le mode système.
- Le changement de barre de titre passe par `readTitleBarMode` et `applyTitleBarMode` (`src/core/layout/titleBarMode.ts`), côté Rust.
- `usePermission(key)` expose une permission aux composants ; les pages Nettoyage et Mises à jour s'en servent pour bloquer leurs actions.
- Une valeur corrompue dans le stockage fait retomber `load()` sur les valeurs par défaut, sans erreur visible.
