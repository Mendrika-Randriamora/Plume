---
title: "Applications"
description: "Inventaire des applications installées, recherche, détails, lancement et désinstallation."
order: 8
---

## Ce que fait la page

La page Applications présente les logiciels installés sous forme de liste unique :

- nom, source (apt, pacman, dnf, flatpak, snap, yay ou manuel) ;
- version et taille quand le gestionnaire les fournit ;
- commande de lancement et fichier `.desktop` sous Linux ;
- désinstallation en un clic, protégée par une confirmation.

L'inventaire est gardé en mémoire ; il n'est reconstruit qu'au premier affichage ou après une actualisation explicite.

## Comment elle procède

### Découverte sous Linux

Plume lit les fichiers `.desktop` dans les dossiers XDG :

```
$XDG_DATA_HOME/applications
$XDG_DATA_DIRS/*/applications
```

À défaut de variables, les chemins classiques sont utilisés :

```
~/.local/share/applications
/usr/share/applications
/usr/local/share/applications
/var/lib/flatpak/exports/share/applications
~/.local/share/flatpak/exports/share/applications
/var/lib/snapd/desktop/applications
```

Chaque fichier est analysé dans son groupe `[Desktop Entry]` :

- `Name`, `Name[fr]`, `Comment` localisés selon la langue du système ;
- `Exec`, `Icon`, `Categories` ;
- `NoDisplay`, `Hidden`, `OnlyShowIn`, `NotShowIn`, `TryExec` pour savoir si l'entrée doit être visible.

Un fichier utilisateur masque toujours l'entrée système du même identifiant. Les applications sans fichier `.desktop` visible n'apparaissent pas.

### Retrouver le paquet propriétaire

Pour chaque application sans origine connue, Plume demande au gestionnaire quel paquet possède le fichier `.desktop` :

| Gestionnaire | Commande |
| --- | --- |
| APT | `dpkg -S` |
| Pacman | `pacman -Qo` |
| RPM / DNF | `rpm -qf` |

Les applications Flatpak et Snap sont reconnues directement par leur chemin. Si aucun paquet n'est trouvé, la source devient `manuel` et la désinstallation est refusée.

Sous Arch, Plume choisit Pacman en priorité si `/etc/os-release` indique `ID=arch`, `ID=omarchy` ou un `ID_LIKE` contenant `arch`. Les paquets absents des dépôts officiels sont marqués `yay` si `yay` est installé, sinon `pacman`.

### Métadonnées

La version et la taille sont lues en une fois par gestionnaire :

| Source | Commande |
| --- | --- |
| APT | `dpkg-query -W -f=${Package}\t${Version}\t${Installed-Size}` |
| RPM | `rpm -qa --qf %{NAME}\t%{VERSION}-%{RELEASE}\t%{SIZE}` |
| Pacman | `pacman -Qi` |
| Flatpak | `flatpak list` |
| Snap | `snap list` |

La taille APT est exprimée en kibioctets ; elle est convertie en octets.

### Recherche

La recherche est purement locale : elle filtre l'inventaire déjà en mémoire, sans lancer de commande. La requête et le texte sont normalisés (minuscules, accents retirés), puis découpés en mots. **Tous les mots** doivent être présents dans la concaténation du nom, de l'identifiant, du nom de paquet et des catégories.

### Désinstallation

| Source | Commande |
| --- | --- |
| APT | `apt-get remove --auto-remove -y <paquet>` |
| DNF | `dnf remove -y <paquet>` |
| Pacman / yay | `pacman -Rns --noconfirm <paquet>` |
| Flatpak | `flatpak uninstall -y <paquet>` |
| Snap | `snap remove <paquet>`, avec attente si une suppression est déjà en cours |

Toutes les commandes système passent par `pkexec`. La commande `snap remove` peut prendre plusieurs minutes (instantané des données utilisateur) : Plume attend jusqu'à **600 secondes** et détecte une suppression déjà lancée pour éviter un faux échec.

### Windows

L'inventaire combine :

- les clés de désinstallation du registre (`HKLM` et `HKCU`, 32 et 64 bits) ;
- les applications du Microsoft Store, listées via PowerShell ;
- les programmes du dossier de démarrage.

Les mises à jour Windows (noms contenant `KB…`) et les entrées de type « update » sont filtrées. La désinstallation exécute la commande `UninstallString` fournie par Windows, avec confirmation puis élévation UAC si nécessaire.

### Lancer une application

Sous Linux, Plume relit le `Exec` du fichier `.desktop`, retire les champs de substitution `%f`, `%u`, `%F`, `%U`, etc., puis lance le programme sans passer par un shell. Sous Windows, la cible est l'exécutable ou le raccourci fourni par le registre.

## Formules et calculs

Recherche : normalisation puis correspondance par inclusion.

```
requête_normalisée = minuscules + suppression des accents
texte_normalisé = nom + identifiant + paquet + catégories
résultat = tous les mots de la requête sont inclus dans le texte
```

Taille APT :

```
octets = kibioctets × 1024
```

## Compatibilité système

- Linux : découverte par fichiers `.desktop`, gestionnaires apt, pacman, dnf, flatpak, snap.
- Windows : registre, Microsoft Store, dossier de démarrage.
- macOS : la page renvoie une liste vide ; l'application est conçue en priorité pour Linux.

## L'essentiel pour débuter

- Une application « manuelle » n'a pas été installée par un paquet : Plume ne sait pas la désinstaller proprement.
- La recherche accepte plusieurs mots, dans n'importe quel ordre, mais tous doivent correspondre.
- La taille affichée est celle du paquet, pas nécessairement l'espace réellement occupé avec les dépendances.
- Désinstaller une application peut supprimer ses préférences. Une confirmation est demandée.

## Détails pour experts

- IPC : `list_applications`, `refresh_applications`, `search_applications`, `get_application_details`, `uninstall_application`, `launch_application`.
- `ApplicationsState` contient un `RwLock<Option<Vec<CachedApplication>>>` ; l'inventaire n'est scanné qu'une fois.
- Les identifiants venant du frontend sont toujours revérifiés dans le cache avant toute action.
- `origin_from_path` reconnaît Flatpak et Snap par le chemin ; `find_owners` interroge sinon le gestionnaire.
- Les désinstallations Snap émettent des événements de progression et attendent la fin réelle du changement.
- Les fichiers `.desktop` sont lus avec un parseur minimal, sans dépendance externe.
