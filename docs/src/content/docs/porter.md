---
title: "Porter"
description: "Ports TCP et UDP ouverts sur la machine, processus propriétaires et arrêt sécurisé."
order: 4
---

## Ce que fait la page

Porter liste les sockets TCP et UDP de la machine :

- numéro de port, protocole, adresse locale et distante ;
- état (`LISTEN`, `UNCONN`, `ESTABLISHED`, etc.) ;
- processus propriétaire quand il peut être identifié ;
- marqueur « système » pour les ports protégés.

On peut filtrer les ports en écoute ou afficher aussi les connexions sortantes, puis arrêter le processus qui occupe un port. Un port tenu par un service critique n'est jamais arrêtable.

## Comment elle procède

### Linux

Plume interroge `ss` :

```
ss -tulpn     # ports en écoute
ss -tupna     # ports en écoute + connexions établies
```

`sudo -n ss` est tenté d'abord. Sans règle `NOPASSWD`, la commande échoue immédiatement et Plume retombe sur `ss` sans privilèges. Le test n'est effectué qu'une seule fois par session.

Chaque ligne est découpée : protocole, état, adresse locale, adresse distante, puis le champ `users:(("nom",pid=123,fd=4))`. L'adresse est débarrassée de son port et des crochets IPv6.

### Windows

Windows ne fournit pas `ss`. Plume lit :

```
netstat -ano
```

La dernière colonne donne le PID ; `sysinfo` fournit le nom du processus correspondant. Les traitements sont lancés avec `CREATE_NO_WINDOW` pour éviter l'ouverture d'une console.

### macOS

La page indique que la plateforme n'est pas prise en charge : l'implémentation `unsupported` renvoie une erreur explicite.

## Sécurité et protection

Un port est considéré comme système lorsque :

- aucun PID n'a pu être lu (processus root masqué sans élévation) ;
- le PID correspond à un processus critique (`systemd`, `dbus-daemon`, `sshd`, `gnome-shell`, `dockerd`, etc.) ;
- le PID vaut 1 ou correspond à Plume.

Sous Linux, une liste de préfixes couvre les threads du noyau : `kworker`, `ksoftirqd`, `rcu_`, `watchdog`, `systemd-journal`, etc. Sous Windows, la liste contient `System`, `smss.exe`, `csrss.exe`, `lsass.exe`, `svchost.exe`, etc.

Avant d'arrêter un processus, Plume rescane la table des ports pour vérifier que le PID possède réellement un port et qu'il n'est pas protégé. Cela empêche d'arrêter un processus quelconque en forgeant un identifiant.

L'arrêt envoie un signal de fin, attend jusqu'à **3 secondes**, puis rapporte le résultat : arrêté, droits insuffisants, protégé, introuvable, délai dépassé ou non pris en charge.

## Formules et calculs

Il n'y a pas de formule de mesure : la page lit des tables du système. Les seuls calculs sont des extractions :

```
port = partie après le dernier « : » de l'adresse locale
adresse = partie avant ce dernier « : »
```

Le tri est : port croissant, puis protocole, puis adresse.

## Compatibilité système

| Élément | Linux | Windows | macOS |
| --- | --- | --- | --- |
| Lecture des ports | `ss` | `netstat -ano` | non pris en charge |
| Nom du processus | `ss` | `sysinfo` | — |
| Élévation | `pkexec` | UAC / PowerShell | — |
| Signal d'arrêt | `SIGTERM` | `taskkill /F` | — |

Sous Linux, l'élévation n'est proposée qu'après un refus de droits explicite. Elle n'est jamais automatique.

## L'essentiel pour débuter

- Un port « en écoute » attend des connexions ; il n'est pas forcément utilisé à cet instant.
- Les ports sans nom de processus sont souvent tenus par des services système protégés.
- `3000`, `5173`, `8000`, `8080` sont des ports classiques de serveurs de développement : c'est souvent là que Porter est utile.
- Arrêter un serveur depuis Porter revient à faire `Ctrl+C` dans son terminal.

## Détails pour experts

- IPC : `list_ports(include_outgoing)`, `stop_port_process(pid, elevate)`, `open_porter_credit`.
- `verify_owner` renvoie un `Result` imbriqué pour distinguer une erreur de lecture d'un refus métier.
- `StopStatus` couvre `Stopped`, `PermissionDenied`, `Protected`, `NotFound`, `Timeout`, `Unsupported`, `ElevationCancelled`, `ElevationUnavailable` et `Failed`.
- Sous Linux, `decode_address` gère les adresses IPv6 de la forme `[::1]:8080`.
- Sous Windows, `is_listening` accepte aussi les libellés localisés (`ÉCOUTE`, `ECOUTE`) et les adresses distantes `0.0.0.0:0`.
- Le crédit du projet Porter original ouvre `https://github.com/t21dev/porter-app`.
