# Fiche projet : Aria Etabli

Ce que cette appli a de propre. À relire avant toute modification, et à tenir à
jour quand l'appli change.

| | |
| --- | --- |
| Nom | Aria Etabli (dépôt et exe : `Aria-Etabli`) |
| Promesse | Ouvre un modèle de langage local, change un réglage, et mesure ce que ça change. |
| Topics GitHub | `llm` `gguf` `llama-cpp` `benchmark` |
| Capture du README | la page « Courbe » avec une courbe tracée ; aucun chemin ni nom de compte à l'écran |
| Symbole de la cartouche | une loupe (`docs/symbole.svg`) |
| Fond animé | des « cases-experts » : de petits carrés qui s'allument et s'éteignent en traversant la fenêtre ; rythme et départ tirés au hasard ; nombre par défaut du socle (2 à 5) |
| Stack | Rust, Tauri 2, Svelte 5 (TypeScript) |
| Socle | la version épinglée dans `appli/Cargo.toml` et `interface/package.json` |
| Modules en option | `fichiers` (désigner un modèle, aucune association), `moteur` (moteurs partagés), `carte-graphique` (occupation déclarée) et `telechargement` (jeu de test) |
| Moteurs et modèles | `llama-server` de `%USERPROFILE%\.Aria\moteurs` : `llama-cpp` 1.x et `llama-prism` 0.x, installés par d'autres applis ; fichiers GGUF désignés par l'utilisateur, jamais réécrits (copiés, avec un seul réglage changé, seulement sur son clic) |
| Droits administrateur | non |
| Démarrage automatique | non |
| Installation | dans `%USERPROFILE%\.Aria-Etabli\programme`, comme toute appli Aria (décision 0008) |
| Port local (interface web) | aucun |
| Données de l'utilisateur | `%USERPROFILE%\.Aria-Etabli` ; secrètes : aucune |
| Écritures hors du dossier de données | le raccourci du Bureau, si la case est cochée ; dans le dossier commun `%USERPROFILE%\.Aria` : le moteur utilisé (`usage.json`) et, pendant une mesure, la mémoire de carte occupée ; sur ton clic, la copie d'un modèle (« Ressortir le modèle ») dans le dossier que tu choisis : des fichiers GGUF neufs, jamais un remplacement, et leur fiche `.json`, écrits d'abord dans un dossier caché `.etabli-copie-…` du même dossier, retiré à la fin |
| Données reprises d'une ancienne version | aucune : la version en Python n'a jamais été publiée |
| Connexions sortantes | `api.github.com` pour chercher une nouvelle version (case des Paramètres), puis `github.com` et son hôte de téléchargement pour le zip, sur ton clic ; `raw.githubusercontent.com` pour le jeu GSM8K, sur ton clic, à un commit figé. Pendant une mesure, `127.0.0.1` vers le serveur lancé par l'appli. Aucune autre |
| Composants tiers embarqués | polices Space Grotesk et IBM Plex Mono, bibliothèque standard de Rust, crates (dont Tauri), paquets npm (`@tauri-apps/api`, Svelte) : détail dans `LICENCES-TIERS.txt` |
| Réussite de la v0.1 | Qwen4-35B-A3B s'ouvre et montre architecture, experts et template ; la vitesse est mesurée pour au moins 5 nombres d'experts actifs ; la courbe qualité contre vitesse se rejoue avec sa configuration complète |
| Prochaine version : objectif | faire de la v0.3 la première version courante : recette cochée |
| Non-objectifs | pas de réentraînement, de quantification, de conversion ni de modification des poids ; jamais d'écriture dans un modèle d'origine (la copie qu'on ressort est un fichier neuf dont seule la métadonnée du nombre d'experts actifs change) ; aucune télémétrie |
| Plateformes | Windows 11 et Windows 10 22H2, 64 bits |
| Budget | exe : 10 Mo au plus ; mémoire au repos, WebView2 compris : 200 Mo au plus ; ouverture : 3 s au plus. Relevés au socle seul (décembre 2026, un PC, un lancement) : 5,5 Mo, 93 Mo, 0,6 s |
