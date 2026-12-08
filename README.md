# Plume

Application de bureau Linux pour garder votre ordinateur léger : mémoire, espace disque,
fichiers oubliés, mises à jour, paquets inutiles. Tauri 2 (Rust + React/TypeScript), icônes Lucide.

## Prérequis (une seule fois)

1. **Node.js 18+** et **Rust** (https://rustup.rs)
2. Bibliothèques système Tauri :
   - Debian/Ubuntu : `sudo apt install libwebkit2gtk-4.1-dev build-essential curl wget file libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev`
   - Fedora : `sudo dnf install webkit2gtk4.1-devel openssl-devel curl wget file libxdo-devel libappindicator-gtk3-devel librsvg2-devel && sudo dnf group install "c-development"`
   - Arch : `sudo pacman -S webkit2gtk-4.1 base-devel curl wget file openssl xdotool libappindicator-gtk3 librsvg`
3. À l'exécution : `polkit` (fenêtre de mot de passe), `xdg-utils` (ouvrir un dossier).

## Lancer / construire

```bash
npm install
npm run tauri dev       # mode développement
npm run tauri build     # paquets dans src-tauri/target/release/bundle/ (.deb, .rpm, .AppImage)
```

Icône personnalisée : `npm run tauri icon mon-logo.png` (remplace src-tauri/icons).

## Ligne de commande

Le binaire installé sert aussi de point d'entrée en terminal :

```bash
plume                # lance l'application
plume help           # liste les commandes
plume version        # version installée
plume check-update   # vérifie les mises à jour sans ouvrir de fenêtre
plume update         # télécharge et installe la mise à jour
plume doc            # sert la documentation locale et l'ouvre dans le navigateur
```

`plume doc` s'appuie sur la documentation construite dans `docs/dist`. En développement, la
construire avec `npm run docs:build` ; elle est aussi générée automatiquement avant chaque
`npm run build`. Les pages sont des fichiers Markdown dans `docs/src/content/docs/`, rendus en
HTML par Astro.


## Structure modulaire

```
src/
  core/            socle partagé : ipc, format, settings, layout, ui
  pages/
    registry.ts    liste des pages (l'ordre = l'ordre du menu)
    home/ updates/ clean/ settings/     UNE PAGE = UN DOSSIER
      index.ts     déclaration (id, libellé, icône, composant)
      XxxPage.tsx  l'écran     api.ts  appels Rust     types.ts  types     components/
src-tauri/src/
  shared/          scanner de /home (ignore node_modules, vendor, venv, dossiers cachés…)
  modules/         home/ updates/ clean/   un module Rust par page
```

**Ajouter une page** : créer `src/pages/ma-page/` avec un `index.ts` exportant `page`, l'ajouter dans
`registry.ts` ; côté Rust, créer `src-tauri/src/modules/ma_page/mod.rs` et enregistrer ses commandes dans `main.rs`.

## À propos & mentions légales

La section **À propos** est accessible dans **Réglages**. Version, éditeur, liens de support,
avertissement, confidentialité, licence MIT, crédits, composants tiers, CGU et politique de
confidentialité sont réunis dans un seul bloc. Tous ses textes et liens se modifient au même endroit :
`src/pages/about/content.json`. Les CGU suivent le modèle classique d'une application open source
sous MIT ; la politique de confidentialité reprend l'ancienne sous-section Réglages, désormais
supprimée, et décrit précisément les données locales et l'unique échange réseau (mises à jour GitHub).

## Comportement et sécurité

- Gestionnaires pris en charge : apt, pacman, dnf. Actions système via `pkexec`.
- Les fichiers vont à la **corbeille** (jamais de suppression définitive) ; seuls `~/.cache/*` et la corbeille sont vidés pour les temporaires.
- Les chemins hors de `/home` sont refusés côté Rust.
- Températures : lues via les capteurs du noyau (hwmon) ; `nvidia-smi` en secours pour le GPU. Un capteur absent n'est simplement pas affiché (la RAM en a rarement).
- Réglages (thème, police, couleur RGB, autorisations) : stockés localement.
- Licences des dépendances : `npm run licenses` régénère `THIRD-PARTY-LICENSES.txt` (paquets npm de
  production + crates Rust). La commande est lancée automatiquement avant `npm run build`, donc avant
  `npm run tauri build`. Le fichier est embarqué comme ressource Tauri et consultable hors ligne
  depuis la section À propos des réglages. `npm run licenses:strict` échoue si une licence incompatible est détectée.
