---
title: "Mises à jour"
description: "Mises à jour des paquets système et mise à jour de Plume lui-même."
order: 5
---

## Ce que fait la page

La page Mises à jour remplit deux rôles distincts :

1. **Système** : détecter les paquets installés qui disposent d'une version plus récente, les mettre à jour, puis proposer de supprimer les paquets devenus inutiles.
2. **Application** : vérifier si une nouvelle version de Plume est publiée sur GitHub, la télécharger, l'installer et relancer l'application.

La partie système est réservée à Linux. La mise à jour de Plume fonctionne sur les trois systèmes de bureau.

## Comment elle procède

### Détection du gestionnaire de paquets

Plume teste les commandes dans cet ordre :

1. `apt-get` (Debian, Ubuntu et dérivés) ;
2. `pacman` (Arch et dérivés) ;
3. `dnf` (Fedora et dérivés).

Si aucune n'existe, la page affiche qu'aucun gestionnaire n'est pris en charge.

### Liste des mises à jour

| Gestionnaire | Commande de lecture | Analyse |
| --- | --- | --- |
| APT | `apt list --upgradable` | lignes contenant `upgradable from`, nom avant `/`, version après |
| Pacman | `checkupdates` si présent, sinon `pacman -Qu` | quatre champs : nom, ancienne version, flèche, nouvelle version |
| DNF | `dnf -q check-update` | trois champs : nom, nouvelle version, dépôt |

Pour APT, un `apt-get update` est exécuté d'abord via `pkexec` afin de rafraîchir les index. Un verrou dpkg occupé par un autre outil est géré avec un délai de **120 secondes** (`DPkg::Lock::Timeout=120`).

### Application des mises à jour

| Gestionnaire | Commande |
| --- | --- |
| APT | `apt-get -y upgrade` |
| Pacman | `pacman -Syu --noconfirm` |
| DNF | `dnf -y upgrade` |

Toutes les commandes administratives passent par `pkexec`, qui affiche la fenêtre de mot de passe du système. Aucune commande n'est exécutée avec un shell.

### Paquets obsolètes

Un paquet obsolète n'est plus requis par aucun paquet installé.

| Gestionnaire | Détection | Suppression |
| --- | --- | --- |
| APT | `apt-get -s autoremove`, lignes `Remv` | `apt-get -y autoremove` |
| Pacman | `pacman -Qdtq` | `pacman -Rns --noconfirm <paquets>` |
| DNF | `dnf -q repoquery --unneeded` | `dnf -y autoremove` |

La liste des paquets obsolètes est mise en cache cinq minutes dans l'interface, car l'obtenir est lent.

### Mise à jour de Plume

Le plugin Tauri `updater` interroge le manifeste publié avec la dernière release GitHub :

```
https://github.com/Mendrika-Randriamora/Plume/releases/latest/download/latest.json
```

Le manifeste contient la version, les notes, la date et, par plateforme, l'URL du paquet et sa signature. La signature est vérifiée avec la clé publique intégrée à `tauri.conf.json`. Un paquet non signé ou modifié est refusé.

Le téléchargement affiche une progression ; une fois installé, Plume se relance. Sur Linux, l'auto-mise à jour concerne le format AppImage ; les paquets `.deb` et `.rpm` doivent être mis à jour par le gestionnaire système.

## Formules et calculs

Il n'y a pas de formule statistique. Les seuls calculs sont :

```
pourcentage_téléchargement = min(99, arrondi(octets_téléchargés / octets_totaux × 100))
```

Le pourcentage passe à 100 à la fin du téléchargement, avant l'installation.

## Compatibilité système

- Mises à jour système : **Linux uniquement**, via apt, pacman ou dnf.
- Mise à jour de Plume : Linux, Windows et macOS.
- L'élévation de droits est propre à chaque système : `pkexec` sous Linux, mécanismes natifs des installateurs sous Windows et macOS.
- Sur une machine sans gestionnaire reconnu, la page système reste vide ; la mise à jour de Plume reste disponible.

## L'essentiel pour débuter

- « Mises à jour système » concerne vos logiciels installés ; « mise à jour de Plume » ne concerne que cette application.
- Une fenêtre de mot de passe peut apparaître : c'est le système qui demande l'autorisation, pas Plume.
- Ne fermez pas l'application pendant une mise à jour système.
- Les paquets obsolètes sont facultatifs à supprimer ; les retirer libère de l'espace sans casser les paquets encore utilisés.

## Détails pour experts

- IPC : `check_updates(refresh)`, `apply_updates()`, `list_obsolete()`, `remove_obsolete()`.
- `exec_root` lance `pkexec env DEBIAN_FRONTEND=noninteractive LC_ALL=C ...`.
- Les codes de sortie `126` et `127` sont traduits en `permission_denied`.
- `is_dpkg_lock_error` reconnaît les messages de verrou dpkg en anglais, car `LC_ALL=C` est forcé.
- Côté frontend, l'état de mise à jour vit dans un store partagé (`live.ts`) : changer de page n'interrompt pas une vérification ou une installation.
- Le plugin updater est enregistré seulement sur les plateformes de bureau.
