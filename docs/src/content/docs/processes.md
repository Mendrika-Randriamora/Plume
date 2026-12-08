---
title: "Processus"
description: "Liste, recherche, détail, arrêt et redémarrage des processus, avec trois méthodes de calcul de la mémoire."
order: 3
---

## Ce que fait la page

La page Processus liste les programmes en cours et permet de :

- rechercher et trier les processus ;
- voir leur consommation CPU, mémoire, lecture et écriture disque ;
- ouvrir une fiche détaillée (commande, exécutable, dossier courant, utilisateur, statut, temps de fonctionnement) ;
- arrêter un processus ou le relancer avec les mêmes arguments, dossier et environnement.

Un processus système ou Plume lui-même ne peut jamais être arrêté depuis cette page.

## Comment elle procède

La liste vient de `sysinfo`. Les threads sont filtrés : seuls les vrais processus sont affichés. L'utilisation CPU est exprimée **en pourcentage d'un cœur** : 100 % signifie un cœur saturé, 400 % sur une machine à huit cœurs signifie quatre cœurs pleins.

Les entrées/sorties disque sont cumulées depuis le lancement du processus. Plume conserve le total précédent de chaque PID et calcule un débit par seconde. Un nouveau processus n'a pas de relevé précédent : son débit initial vaut zéro.

### Les trois méthodes de mémoire

Sous Linux, le réglage `Mémoire des processus` propose trois mesures :

| Méthode | Formule | Usage |
| --- | --- | --- |
| RSS | mémoire résidente totale | valeur brute, mémoire partagée incluse |
| Privée | RSS − mémoire partagée | proche du moniteur GNOME |
| PSS | mémoire privée + quote-part de la mémoire partagée | la plus juste entre processus |

RSS et mémoire partagée sont lus dans `/proc/<pid>/statm`, en pages, puis multipliés par la taille de page du système :

```
octets = pages × taille_page
```

La taille de page est lue une seule fois avec `sysconf(_SC_PAGESIZE)` ; la valeur de repli est 4 096 octets.

Le PSS est lu dans `/proc/<pid>/smaps_rollup`. Cette lecture est coûteuse : elle est mise en cache **5 secondes** et n'est faite que pour les processus réellement affichés (après filtre, tri et limite).

Sous Windows et macOS, la mesure choisie retombe sur le RSS fourni par `sysinfo`. Les méthodes privée et PSS sont donc proposées uniquement sous Linux.

### Arrêt et redémarrage

L'arrêt envoie `SIGTERM` (ou l'équivalent système). Plume attend ensuite jusqu'à **3 secondes** que le processus disparaisse ou devienne zombie. Si les droits manquent, une fenêtre d'élévation permet de relancer l'arrêt avec les privilèges système.

Le redémarrage lit d'abord la ligne de commande, le répertoire de travail et l'environnement, arrête le processus, attend sa fin, puis relance le programme avec ces informations. Un processus protégé (`PID ≤ 1` ou PID de Plume) est refusé.

## Formules et calculs

Débit de lecture ou d'écriture :

```
débit = (octets_cumulés_actuels - octets_cumulés_précédents) / temps_écoulé
```

Le débit vaut zéro si l'intervalle sort de `0,2 s–5 s`, pour éviter les valeurs aberrantes.

Mémoire privée Linux :

```
privée = max(0, RSS - partagée)
```

Mémoire PSS d'une application composée de plusieurs processus :

```
PSS_total = Σ PSS(processus)
```

## Compatibilité système

- La liste, le CPU, la mémoire, les détails et l'arrêt passent par `sysinfo`, disponible sur Linux, Windows et macOS.
- Les méthodes privée et PSS sont Linux uniquement.
- L'élévation de droits utilise `pkexec` sous Linux, le prompt UAC sous Windows.
- Le redémarrage dépend de la capacité à relire la ligne de commande et l'environnement ; certains processus protégés ne l'exposent pas.

## L'essentiel pour débuter

- Un pourcentage CPU de 100 % correspond à un seul cœur, pas à toute la machine.
- La mémoire « privée » est souvent plus basse que la RSS : elle ne compte pas les bibliothèques partagées.
- La PSS est la meilleure estimation, mais elle est plus lente à lire ; c'est pour cela qu'elle est mise en cache.
- Arrêter un processus peut faire perdre des données non enregistrées. Plume demande une confirmation.

## Détails pour experts

- `ProcessesState` conserve `System`, un horodatage et un cache PSS.
- `list_processes` rafraîchit CPU, mémoire et E/S, puis trie par mémoire décroissante.
- `process_memories` ne lit que les PID fournis par le frontend, ce qui évite de parcourir `smaps_rollup` pour toute la table.
- `process_details` rafraîchit `ProcessRefreshKind::everything()` pour un PID.
- `is_protected` refuse `pid <= 1` et le PID courant.
- Sous Linux, l'élévation passe par `kill -TERM` via `pkexec` ; les autres cas utilisent `Signal::Term`.
- Les IPC sont `list_processes`, `process_memories`, `process_details`, `stop_process` et `restart_process`.
