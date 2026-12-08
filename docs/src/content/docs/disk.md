---
title: "Disque"
description: "Partitions montées, espace utilisé, type de disque et périphériques amovibles."
order: 7
---

## Ce que fait la page

La page Disque affiche toutes les partitions montées :

- point de montage et appareil ;
- système de fichiers et type de disque (SSD, HDD, inconnu) ;
- espace total, disponible et utilisé ;
- caractère amovible ou lecture seule.

Les montages techniques sont masqués pour garder une liste lisible.

## Comment elle procède

La liste vient de `sysinfo::Disks`, qui interroge les points de montage du système.

Trois filtres sont appliqués :

1. les partitions de taille nulle sont ignorées ;
2. les systèmes de fichiers `squashfs` sont masqués ;
3. les montages commençant par `/snap/` sont masqués.

Les paquets Snap sont montés en lecture seule dans des images squashfs : ce ne sont pas des partitions physiques. Les afficher noierait les vrais disques.

### Classement

Les partitions sont triées par rang, puis par point de montage :

| Rang | Cas |
| --- | --- |
| 0 | montage `/` |
| 1 | montage contenant `efi` (insensible à la casse) |
| 2 | partition interne |
| 3 | partition amovible |

Une partition est considérée comme externe si elle est déclarée amovible par le système, ou si son point de montage commence par `/media/` ou `/run/media/`.

## Formules et calculs

Espace utilisé :

```
utilisé = max(0, total - disponible)
```

Le pourcentage affiché est calculé côté interface :

```
pourcentage = arrondi(utilisé / total × 100)
```

Si le total vaut zéro, le pourcentage vaut zéro.

## Compatibilité système

- La lecture des partitions et des types SSD/HDD passe par `sysinfo`, disponible sur Linux, Windows et macOS.
- La détection des montages amovibles par `/media/` et `/run/media/` est une convention Linux.
- Le masquage des montages Snap et `squashfs` est spécifique à Linux.

## L'essentiel pour débuter

- « Disponible » est l'espace que vous pouvez encore utiliser ; ce n'est pas exactement « libre », car le système réserve parfois une marge.
- Une partition EFI est normale : elle sert au démarrage de l'ordinateur et reste petite.
- Un disque externe branché apparaît généralement en dernier.
- Les montages Snap que vous voyez dans certains outils ne sont pas de vrais disques ; Plume les cache.

## Détails pour experts

- IPC : `list_partitions()`.
- Le type est converti en `SSD`, `HDD` ou `Unknown` depuis `DiskKind`.
- `is_external` combine `is_removable()` et les préfixes de montage Linux.
- `sort_rank` donne la priorité à `/`, puis EFI, puis interne, puis amovible.
- `read_only` vient directement de `Disk::is_read_only()`.
