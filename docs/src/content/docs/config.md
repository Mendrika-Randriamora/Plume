---
title: "Configuration"
description: "Édition de fichiers de configuration connus, recherche, validation, sauvegardes et restauration."
order: 10
---

## Ce que fait la page

La page Configuration est un éditeur de fichiers texte système et utilisateur :

- catalogue de fichiers connus (shell, réseau, démarrage, applications) ;
- navigateur limité à `~/.config` et `/etc` ;
- recherche floue dans un index de fichiers ;
- éditeur avec coloration syntaxique ;
- validation avant écriture quand le catalogue fournit une commande ;
- sauvegarde automatique et restauration ;
- favoris.

La page est réservée à Linux.

## Comment elle procède

### Catalogue

Un fichier `configs.json` embarqué décrit les configurations connues :

```json
{
  "id": "...",
  "label": "...",
  "description": "...",
  "path": "~/.config/...",
  "category": "Système | Réseau | Démarrage | Shell | Applications",
  "language": "shell | ini | yaml | toml | json | xml | nginx | dockerfile | plaintext",
  "root": true,
  "validate": ["commande", "argument", "{file}"],
  "danger": "low | medium | high"
}
```

`~` est développé vers le dossier personnel. Le catalogue n'affiche que les fichiers qui existent réellement : un simple `stat`, pas de parcours récursif.

### Index et recherche

L'index est construit une seule fois, en arrière-plan, dans un thread séparé.

- racines : `/etc` et `~/.config` ;
- profondeur maximale : **8** ;
- taille maximale d'un fichier indexé : **2 Mio** ;
- nombre maximal d'éléments : **12 000** ;
- liens symboliques non suivis ;
- dossiers de caches ignorés : `Cache`, `Code Cache`, `GPUCache`, `node_modules`, `.git`, `Local Storage`, etc.

La recherche s'effectue uniquement en mémoire. Chaque chemin reçoit un score :

```
si la requête est une sous-chaîne :
    score = 120 - min(position, 80)
    + 80 si le nom de fichier commence par la requête
    + 40 si le nom de fichier contient la requête

sinon, correspondance floue caractère par caractère :
    +4 si le caractère trouvé est immédiatement après le précédent
    +1 sinon
```

Les résultats sont triés par score décroissant, puis par chemin, et limités à **60**.

### Lecture

- Taille maximale lue : **8 Mio**.
- Un fichier de plus de **1 Mio** est ouvert en lecture seule.
- Un fichier binaire (octet nul dans les 8 192 premiers octets, ou UTF-8 invalide) est refusé.
- Les fichiers de `/etc` peuvent être lus via `pkexec cat` si les droits manquent.

### Écriture

1. Le chemin est résolu et validé : il doit rester dans `~/.config` ou `/etc`.
2. La taille maximale est de **4 Mio**.
3. Le contenu actuel est relu ; si rien n'a changé, aucune écriture n'a lieu.
4. La commande de validation du catalogue est exécutée sur un fichier temporaire ; `{file}` est remplacé par son chemin.
5. Une sauvegarde de l'ancien contenu est créée.
6. L'écriture est atomique : fichier temporaire, synchronisation, puis renommage. Les permissions sont conservées.

Pour un fichier de `/etc`, l'écriture passe par `pkexec install` en conservant le propriétaire, le groupe et le mode. Une erreur de permission est traduite en message clair.

### Sauvegardes

Les sauvegardes sont stockées hors de la configuration éditée :

```
<dossier de données utilisateur>/plume/backups/<nom_sécurisé>/
```

Chaque sauvegarde contient deux fichiers portant le même identifiant milliseconde :

- `<id>.bak` : le contenu ;
- `<id>.json` : le chemin d'origine, la date et la taille.

La taille maximale d'une sauvegarde est de **4 Mio**. Les fichiers sont créés en mode `0600` et le dossier en `0700` sous Unix.

### Comparaison

L'aperçu des modifications utilise un diff ligne à ligne par plus longue sous-séquence commune (LCS). Au-delà de **1 500 lignes** de part et d'autre, la comparaison est abandonnée et signalée comme tronquée, pour ne jamais figer l'interface.

## Formules et calculs

Score de recherche : voir la formule ci-dessus.

Diff LCS :

```
table[i][j] = table[i+1][j+1] + 1                 si a[i] == b[j]
            = max(table[i+1][j], table[i][j+1])   sinon
```

La reconstruction parcourt la table : égalité → ligne conservée ; sinon on avance du côté qui garde la plus longue sous-séquence, en marquant la ligne supprimée ou ajoutée.

## Compatibilité système

- La page est **Linux uniquement** : `/etc`, `pkexec`, chemins XDG.
- Le catalogue et les sauvegardes fonctionnent aussi ailleurs dans l'absolu, mais l'interface est masquée sur les autres systèmes.
- L'éditeur CodeMirror charge les modes de coloration à la demande ; un langage inconnu retombe en texte brut.

## L'essentiel pour débuter

- Modifier un fichier système peut empêcher un service de démarrer. Une sauvegarde est créée automatiquement avant chaque écriture.
- La validation ne remplace pas une relecture : elle vérifie seulement que le fichier est syntaxiquement acceptable pour l'outil concerné.
- Un fichier trop gros est ouvert en lecture seule pour protéger l'interface.
- Utilisez la restauration si une modification casse quelque chose.

## Détails pour experts

- IPC : `config_supported`, `list_known_configs`, `read_config`, `write_config`, `list_dir`, `start_index`, `index_status`, `search_configs`, `list_backups`, `restore_backup`, `list_favorites`, `add_favorite`, `remove_favorite`.
- `paths::allowed_file` canonicalise le chemin, suit les liens et vérifie l'appartenance à `~` ou `/etc`.
- `write_config` exige `root=true` pour un fichier de `/etc`, et refuse `root=true` pour un fichier utilisateur.
- La validation root passe par `pkexec` ; les codes `126` et `127` deviennent `permission_denied`.
- Les erreurs peuvent contenir un détail après `|`, tronqué à 1 200 caractères.
- Les favoris sont stockés dans un fichier JSON dédié du dossier de données Plume.
- L'index est protégé par un `Mutex<IndexCache>` et ne peut pas être lancé deux fois.
