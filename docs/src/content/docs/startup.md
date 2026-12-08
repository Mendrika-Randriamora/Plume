---
title: "Démarrage"
description: "Programmes lancés à l'ouverture de session et tâches planifiées, avec activation et suppression."
order: 9
---

## Ce que fait la page

Cette page liste ce qui démarre automatiquement :

- les programmes lancés à l'ouverture de session ;
- les tâches planifiées (cron sous Linux, Planificateur de tâches sous Windows).

On peut ajouter une entrée, l'activer ou la désactiver, et la supprimer. Les entrées créées par Plume sont modifiables ; celles du système sont en lecture seule.

## Comment elle procède

### Linux — ouverture de session

Les fichiers du dossier `~/.config/autostart` sont lus :

- seuls les fichiers `.desktop` de type `Application` sont retenus ;
- une entrée `Hidden=true` est ignorée ;
- `X-GNOME-Autostart-enabled=false` signifie « désactivée » ;
- `Exec`, `Name` et le marqueur `X-Plume-Autostart=true` sont lus.

Une entrée est supprimable ou activable uniquement si elle contient `X-Plume-Autostart=true`. Les autres restent visibles mais protégées.

Les fichiers créés par Plume suivent le modèle :

```ini
[Desktop Entry]
Type=Application
Name=Nom saisi
Comment=Lancé par Plume à l'ouverture de session
Exec=commande
Terminal=false
X-Plume-Autostart=true
X-GNOME-Autostart-enabled=true
```

Le nom de fichier est un slug du nom saisi, préfixé par `plume-startup-`, avec un suffixe numérique en cas de collision.

### Linux — cron

Les tâches planifiées sont stockées dans la crontab de l'utilisateur, avec un marqueur :

```
# plume-startup:<identifiant>|<nom>
<minute> <heure> <jour> <mois> <jour_semaine> <commande>
```

Plume ne modifie que les lignes situées juste après son marqueur. Les autres lignes de la crontab sont conservées telles quelles.

Une désactivation commente la ligne de commande ; une réactivation la décommente. La suppression retire le marqueur et sa ligne.

Comme une tâche cron n'hérite pas de la session graphique, Plume préfixe la commande par les variables utiles :

```
PATH, DISPLAY, WAYLAND_DISPLAY, XDG_RUNTIME_DIR, XAUTHORITY, DBUS_SESSION_BUS_ADDRESS
```

Les valeurs contenant un espace, une apostrophe ou un `%` sont ignorées pour ne pas casser la ligne. Dans une crontab, un `%` non échappé est traduit en retour à la ligne : les `%` de la commande sont donc échappés.

L'expression cron doit comporter exactement **cinq champs**. Chaque champ accepte :

- `*` ;
- un nombre dans sa plage ;
- une plage `début-fin` ;
- une liste `a,b,c` ;
- un pas `*/n` ou `début-fin/n`.

Bornes : minutes 0–59, heures 0–23, jour du mois 1–31, mois 1–12, jour de la semaine 0–7.

### Windows

Trois sources sont combinées :

1. **Registre** : `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`, avec suivi de `StartupApproved\Run` pour l'état activé.
2. **Dossier Démarrage** : les raccourcis visibles du dossier `Startup` de l'utilisateur, en lecture seule.
3. **Planificateur de tâches** : les tâches du dossier `\Plume\`, créées et gérées via `schtasks.exe`.

L'ajout d'une tâche planifiée utilise les arguments `/Create /SC <type> /TN \\Plume\\<nom> /TR <commande> /RL LIMITED`. Les sorties de `schtasks` sont décodées en UTF-8, UTF-16 LE ou UTF-16 BE selon leur en-tête.

### macOS

L'API renvoie `unsupported_platform` : la page n'est pas disponible sur macOS.

## Formules et calculs

Il n'y a pas de calcul de mesure. Les opérations sont des transformations de texte :

```
slug(nom) = caractères alphanumériques en minuscules, les autres remplacés par « - »
identifiant = horodatage en nanosecondes + PID
```

L'identifiant de tâche cron combine le temps Unix en nanosecondes et le PID pour rester unique.

## Compatibilité système

| Fonction | Linux | Windows | macOS |
| --- | --- | --- | --- |
| Ouverture de session | `~/.config/autostart` | registre Run + dossier Démarrage | non |
| Tâches planifiées | `crontab` | Planificateur de tâches | non |
| Élévation | aucune | UAC pour certaines tâches | non |

## L'essentiel pour débuter

- Un programme peut démarrer sans être listé ici : il peut être lancé par un service système ou par un autre programme.
- Les entrées système sont visibles mais non modifiables : Plume ne touche qu'à ses propres entrées.
- Une tâche planifiée cron n'a pas d'environnement graphique par défaut ; Plume recopie les variables de session pour les applications de bureau.
- Désactiver une entrée ne la supprime pas : vous pouvez la réactiver plus tard.

## Détails pour experts

- IPC : `list_startup_entries`, `create_startup_entry`, `set_startup_entry_enabled`, `remove_startup_entry`.
- Les identifiants sont préfixés : `autostart:<fichier>`, `cron:<id>`, `run:<valeur>`, `task:<nom>`, `folder:<fichier>`.
- `StartupList` expose `autostart_supported` et `cron_supported` pour masquer les actions impossibles.
- La crontab est réécrite dans un fichier temporaire en mode `0600`, puis passée à `crontab <fichier>`.
- Le champ `managed` indique si Plume peut modifier l'entrée.
- Les commandes Windows sont lancées avec `CREATE_NO_WINDOW` pour éviter l'ouverture d'une console.
