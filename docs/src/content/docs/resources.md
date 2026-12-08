---
title: "Ressources"
description: "Courbes temps réel du processeur, de la mémoire, du réseau et du disque."
order: 2
---

## Ce que fait la page

La page Ressources affiche quatre familles de mesures :

- l'utilisation du processeur, globale et par cœur ;
- la mémoire vive et le swap ;
- les débits réseau entrants et sortants ;
- les lectures et écritures disque.

Les données sont conservées sous forme d'historique glissant d'environ **une minute**, puis tracées avec ECharts. Comme le relevé tourne même hors de la page, les courbes sont déjà remplies à l'ouverture.

## Comment elle procède

`resource_snapshot` conserve un état entre les appels. C'est indispensable : `sysinfo` calcule les débits en comparant deux relevés successifs.

À chaque appel :

1. la mémoire et l'usage CPU sont rafraîchis ;
2. les compteurs réseau de toutes les interfaces sont additionnés, sauf la boucle locale `lo` ;
3. les compteurs disque du système sont relus ;
4. le temps écoulé depuis l'appel précédent sert à calculer des débits par seconde.

### Réseau

Les compteurs cumulés (`total_received`, `total_transmitted`) sont additionnés sur toutes les interfaces, puis le débit est obtenu par différence. La boucle locale est exclue pour ne pas gonfler les chiffres avec le trafic interne.

### Disque sous Linux

Plume identifie l'appareil bloc qui porte le dossier personnel :

1. lecture de `/proc/mounts` ;
2. sélection du point de montage le plus spécifique contenant `~` ;
3. lecture de `/sys/class/block/<appareil>/stat`.

Les colonnes 3 et 7 de ce fichier sont des secteurs de 512 octets :

```
octets_lus     = colonne_3 × 512
octets_écrits  = colonne_7 × 512
```

Sur les autres systèmes, `sysinfo` ne fournit pas ces compteurs de la même façon : les débits disque restent à zéro. Le reste de la page continue de fonctionner.

## Formules et calculs

Débit entre deux relevés :

```
débit = (valeur_actuelle - valeur_précédente) / temps_écoulé
```

Le calcul n'est accepté que si le temps écoulé est compris entre **0,2 et 5 secondes**. Un double appel trop rapide ou une page restée longtemps fermée donnerait un débit faux ; il vaut mieux afficher zéro.

Occupation mémoire en pourcentage :

```
pourcentage = (utilisé / total) × 100
```

La taille de l'historique s'adapte à la fréquence choisie pour toujours couvrir environ 60 secondes :

```
taille_historique = max(6, arrondi(60 000 ms / intervalle_ms))
```

Par exemple, à 1 000 ms, on garde 60 points ; à 10 000 ms, on garde 6 points.

## Compatibilité système

| Mesure | Linux | Windows | macOS |
| --- | --- | --- | --- |
| CPU global et par cœur | oui | oui | oui |
| Mémoire et swap | oui | oui | oui |
| Réseau | oui | oui | oui |
| Disque (débit) | oui | non | non |

Sous Linux uniquement, `/proc/mounts` échappe certains caractères en octal (espaces, etc.) ; Plume décode ces séquences avant de comparer les chemins.

## L'essentiel pour débuter

- Un débit réseau qui redescend à zéro signifie souvent que l'interface a été réinitialisée.
- Le débit disque mesure l'appareil qui contient votre dossier personnel, pas tous les disques de la machine.
- La fréquence de rafraîchissement se règle dans les préférences. Plus elle est élevée, plus les courbes sont fines, mais plus l'application travaille souvent.
- Les courbes sont des instantanés : un pic très court peut ne pas être visible si l'intervalle est long.

## Détails pour experts

- Les IPC concernées sont `resource_snapshot` et le module `ResourcesState`.
- `rate()` retourne `0` hors de la fenêtre `0,2 s–5 s` et pour tout compteur qui recule.
- `home_device()` retient le montage dont la longueur de chemin est maximale.
- `block_io()` lit les champs 2 et 6 (index base zéro) du fichier `stat`.
- Côté frontend, `sampleResources` évite l'empilement des appels grâce à un verrou `busy` et publie l'état via `useSyncExternalStore`.
- Les options ECharts désactivent l'animation pour ne pas fausser la lecture des courbes temps réel.
