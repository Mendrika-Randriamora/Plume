---
title: "Diagnostic"
description: "Relevé temporisé de la machine, analyse locale des pics et fichier JSON exportable."
order: 13
---

## Ce que fait la page

La page Diagnostic enregistre l'activité de la machine pendant une durée choisie, puis produit un bilan :

- un **score** de 0 à 100 et un statut (bon, à surveiller, critique) ;
- les pics et moyennes de CPU, mémoire, swap, disque et température ;
- les applications qui ont le plus consommé ;
- les services en échec et les erreurs du journal système ;
- un fichier JSON complet, conservé localement.

L'analyse est **entièrement locale** : aucune donnée n'est envoyée sur Internet et aucun modèle externe n'intervient. Les conseils sont produits par des seuils déterministes, lisibles et stables.

## Comment elle procède

### Lancement

Le relevé dure entre **10 et 300 secondes**. La cadence d'échantillonnage s'adapte à la durée pour rester légère :

| Durée | Intervalle entre deux mesures |
| --- | --- |
| 10 à 90 s | 1 s |
| 91 à 240 s | 2 s |
| 241 à 300 s | 3 s |

Avant de démarrer, Plume vérifie qu'aucun autre relevé n'est en cours et que le délai minimal entre deux relevés est écoulé. Un seul relevé peut tourner à la fois ; l'annulation est un simple drapeau lu à chaque courte attente, ce qui interrompt le relevé sans attendre la fin.

Un relevé annulé n'écrit aucun fichier et ne déclenche pas le délai d'attente.

### Collecte

Toutes les secondes (ou plus), Plume relit :

- l'usage CPU global et par cœur ;
- la mémoire vive et le swap ;
- l'occupation de chaque disque ;
- les températures des capteurs ;
- les débits réseau ;
- la charge moyenne.

Toutes les **10 secondes**, un instantané « top 5 » conserve les cinq applications les plus gourmandes en CPU et les cinq plus gourmandes en mémoire. Plume regroupe les processus portant le même nom et additionne leur CPU et leur RSS.

À la fin, deux extras Linux sont tentés : `systemctl --failed` et les erreurs récentes du journal. Une erreur sur ces commandes laisse simplement le champ absent, sans faire échouer le diagnostic.

### Analyse

Pour chaque grandeur, Plume retient le **pic** observé, et la **moyenne** pour le CPU. Chaque valeur est classée :

| Mesure | Avertissement | Critique |
| --- | --- | --- |
| CPU moyen | 75 % | 90 % |
| Pic CPU | 90 % | 98 % |
| Mémoire | 85 % | 95 % |
| Swap | 25 % | 75 % |
| Disque | 90 % | 95 % |
| Température | 80 °C | 90 °C |

Un service en échec déclenche toujours un avertissement. Plus de **20 erreurs** dans le journal en déclenchent un aussi.

Une application est signalée si elle concentre à elle seule une part importante de la machine :

```
part_cpu    = cpu_application / (cœurs × 100) × 100
part_mémoire = mémoire_application / mémoire_totale × 100
```

Le seuil est de **80 %** pour un avertissement et **95 %** (CPU) ou **80 %** (mémoire) pour un niveau critique.

### Score

Le score part de 100 et retire des points pour chaque constat :

```
critique    → −25
avertissement → −12
information → −3
```

Le résultat est borné entre 0 et 100. Le statut global est :

- **critique** dès qu'un constat critique existe ;
- **à surveiller** dès qu'un avertissement existe ;
- **bon** sinon.

### Conservation

Les relevés sont stockés dans le dossier de données de Plume :

```
<données de l'application>/diagnostics/
```

Plume conserve les **10 derniers**. Chaque fichier contient les métadonnées, les échantillons, les instantanés d'applications et les extras. Un relevé peut être relu, ouvert dans l'éditeur JSON du système, ou son dossier révélé dans le gestionnaire de fichiers.

### Délai entre deux relevés

Le délai est réglable de **0 à 720 heures** (30 jours), avec **5 heures** par défaut. Le temps restant est calculé ainsi :

```
restant = max(0, délai - (maintenant - dernier_relevé))
```

En développement uniquement, la variable d'environnement `PLUME_DIAGNOSTIC_BYPASS_COOLDOWN` permet de contourner ce délai.

## Formules et calculs

Moyenne CPU :

```
moyenne_cpu = Σ(cpu_global) / nombre_d_échantillons
```

Occupation d'un disque :

```
pourcentage = (total - disponible) / total × 100
```

Occupation mémoire et swap : même formule. Une valeur n'est calculée que si le total est supérieur à zéro.

Les valeurs sont arrondies à une décimale pour l'affichage et le rapport. Les températures ne sont retenues que si elles sont finies et comprises dans un intervalle plausible.

## Compatibilité système

- Le relevé CPU, mémoire, disque, réseau et processus fonctionne sur Linux, Windows et macOS via `sysinfo`.
- La charge moyenne et les extras (`systemctl`, journal) sont **Linux uniquement** ; ailleurs, ces champs restent absents.
- Les capteurs de température dépendent du matériel ; sans capteur, la ligne correspondante n'apparaît pas.
- L'ouverture du fichier ou du dossier utilise l'outil du système (`xdg-open`, `explorer`, `open`).

## L'essentiel pour débuter

- Lancez un diagnostic quand la machine semble lente : le relevé capte les pics que l'œil ne voit pas.
- Un score bas n'est pas une panne : il indique une ressource très sollicitée pendant le relevé.
- Un relevé court (30 s) suffit pour un incident ponctuel ; un relevé long (5 min) est plus représentatif d'une utilisation normale.
- Le délai entre deux relevés évite de surcharger la machine et de produire des mesures redondantes.
- Les erreurs du journal ne sont pas toutes graves : certains pilotes écrivent des messages répétés sans conséquence.

## Détails pour experts

- Constantes Rust : `MIN_DURATION_SECS = 10`, `MAX_DURATION_SECS = 300`, `MAX_COOLDOWN_SECS = 30 j`.
- IPC : `get_diagnostic_state`, `start_diagnostic`, `cancel_diagnostic`, `read_diagnostic_report`, `open_diagnostic_file`, `reveal`.
- La progression est émise par l'événement `diagnostic-progress` (`elapsed_secs`, `duration_secs`, `sample_count`).
- `DiagnosticState` protège un `Runtime` (en cours, annulation, horodatage) par un `Mutex`.
- L'analyse vit dans `report.rs` ; la collecte dans `collect.rs` ; les extras Linux dans `linux.rs`.
- `top_applications` conserve le **maximum** observé par application sur tous les instantanés, pas la moyenne, pour ne pas diluer un pic.
- Les erreurs de délai sont renvoyées sous la forme `diagnostic_cooldown:<secondes>` et traduites côté interface.
- `SCHEMA_VERSION` identifie le format du fichier JSON pour les évolutions futures.
