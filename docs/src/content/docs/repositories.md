---
title: "Dépôts"
description: "Gestion des dépôts de paquets APT, DNF et Pacman : lecture, ajout, modification, activation et suppression."
order: 11
---

## Ce que fait la page

La page Dépôts liste les sources de logiciels configurées sur la machine :

- nom, URL, suite et composants pour APT ;
- nom, URL et clé GPG pour DNF ;
- sections et serveurs pour Pacman.

Pour chaque dépôt, on peut l'activer ou le désactiver, le modifier, et le supprimer. Les fichiers créés par Plume sont signalés et peuvent être retirés entièrement ; les fichiers du système sont seulement modifiés ligne par ligne.

La page est réservée à Linux : elle s'appuie sur les fichiers de configuration des gestionnaires de paquets.

## Comment elle procède

Le gestionnaire est détecté avec la même logique que la page Mises à jour : `apt-get`, puis `dnf`, puis `pacman`.

### APT

Deux formats de fichiers sont lus :

| Fichier | Format | Lecture |
| --- | --- | --- |
| `/etc/apt/sources.list` et `/etc/apt/sources.list.d/*.list` | une ligne par dépôt | `deb <url> <suite> <composants>` |
| `/etc/apt/sources.list.d/*.sources` | un bloc par dépôt (deb822) | `URIs`, `Suites`, `Components`, `Enabled` |

Une ligne commentée avec `#` est considérée comme désactivée, mais reste listée. Dans le format deb822, c'est le champ `Enabled:` qui porte l'état ; Plume l'ajoute s'il manque.

La modification conserve les options entre crochets, par exemple `[arch=amd64 signed-by=/usr/share/keyrings/...]`.

### DNF et dérivés

Les fichiers `/etc/yum.repos.d/*.repo` sont découpés en sections `[nom]`. Pour chaque section, Plume lit :

- `name` ;
- `baseurl`, ou à défaut `metalink` puis `mirrorlist` ;
- `enabled` : absent, `1` ou `true` signifient actif ;
- `gpgkey`.

L'activation écrit `enabled=1` ou `enabled=0` dans la section concernée.

### Pacman

`/etc/pacman.conf` est lu section par section. La section `[options]` est ignorée. Pour les autres, Plume conserve les lignes `Server = …` et `Include = …`. Un dépôt Pacman n'a pas d'état désactivé : il est toujours listé comme actif.

### Écriture protégée

Toutes les écritures passent par une commande élevée (`pkexec`). Le contenu est d'abord écrit dans un fichier temporaire, puis installé à la place du fichier d'origine en conservant propriétaire, groupe et permissions. Aucun shell n'est utilisé : les arguments sont passés directement.

Les chemins sont vérifiés avant toute action : ils doivent rester dans le dossier attendu (`/etc/apt/sources.list.d`, `/etc/yum.repos.d` ou correspondre exactement à `/etc/apt/sources.list` et `/etc/pacman.conf`).

### Ajout et suppression

Un dépôt ajouté est écrit dans un fichier préfixé `plume-` :

```
/etc/apt/sources.list.d/plume-<slug>.list
/etc/yum.repos.d/plume-<slug>.repo
[plume-<slug>] dans /etc/pacman.conf
```

Un fichier `plume-…` qui ne contient plus aucun dépôt est supprimé. Un fichier système n'est jamais supprimé : seule l'entrée visée est retirée.

Le nom saisi devient un *slug* : les caractères non alphanumériques sont remplacés par des tirets, les majuscules passées en minuscules. Deux dépôts portant le même nom ne peuvent pas coexister.

## Formules et calculs

Il n'y a pas de mesure physique. Les seules transformations sont textuelles :

```
slug(nom) = suites de caractères alphanumériques en minuscules, séparées par un tiret
```

Pour APT, la suite proposée par défaut est le nom de code de la distribution, lu dans `/etc/os-release` (`VERSION_CODENAME` puis `UBUNTU_CODENAME`).

Pour DNF, quand aucune clé GPG n'est fournie :

```
gpgcheck=0
```

Sinon :

```
gpgcheck=1
gpgkey=<url de la clé>
```

## Compatibilité système

- APT : Debian, Ubuntu et dérivés.
- DNF : Fedora, RHEL et dérivés.
- Pacman : Arch et dérivés.
- macOS et Windows : non pris en charge ; la page n'est pas proposée.
- L'élévation utilise `pkexec` ; une fenêtre de mot de passe peut apparaître à chaque écriture.

## L'essentiel pour débuter

- Un dépôt est une « adresse » où le système va chercher des logiciels et leurs mises à jour.
- Désactiver un dépôt ne le supprime pas : il reste visible et peut être réactivé.
- Ajouter un dépôt inconnu peut exposer la machine à des paquets non fiables. Vérifiez l'URL et la clé GPG.
- Les entrées sans mention « Plume » viennent de votre distribution : modifiez-les avec prudence.
- Une erreur de syntaxe dans un fichier de dépôt peut bloquer toutes les mises à jour. Une sauvegarde n'est pas automatique ici : notez l'état avant de modifier.

## Détails pour experts

- IPC : `list_repositories`, `add_repository`, `update_repository`, `remove_repository`, `set_repository_enabled`.
- Les identifiants encodent gestionnaire, type, chemin et clé : `apt|sources|<chemin>|<index>`, `dnf|repo|<chemin>|<section>`, `pacman|section|/etc/pacman.conf|<section>`.
- `is_managed(path)` reconnaît les fichiers dont le nom commence par `plume-`.
- `is_safe_path` refuse tout composant `..` et tout chemin hors du dossier autorisé.
- `root_write` et `root_remove` passent par `pkexec` via le module `updates`.
- Les champs `suite`, `components` et `gpg_key` sont propres au gestionnaire ; ils restent vides quand ils n'ont pas de sens.
