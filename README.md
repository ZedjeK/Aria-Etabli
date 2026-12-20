<p align="center">
  <img src="docs/logo.png" width="160"
    alt="Logo d'Aria Etabli : le A néon de la famille Aria dans sa cartouche, avec une loupe orange">
</p>

<h1 align="center">Aria Etabli</h1>

<p align="center">
  <strong>Ouvre un modèle de langage local, change un réglage, et mesure ce que ça change.</strong>
</p>

<p align="center">
  <a href="https://github.com/ZedjeK/Aria-Etabli/releases/latest">
    <img src="https://img.shields.io/github/v/release/ZedjeK/Aria-Etabli?include_prereleases&label=version&color=f28c28"
      alt="Dernière version">
  </a>
  <img src="https://img.shields.io/badge/Windows-10%20%7C%2011%20x64-0078d4" alt="Windows 10 ou 11, 64 bits">
  <img src="https://img.shields.io/badge/t%C3%A9l%C3%A9m%C3%A9trie-aucune-2ea44f" alt="Aucune télémétrie">
  <a href="LICENSE">
    <img src="https://img.shields.io/github/license/ZedjeK/Aria-Etabli?label=licence&color=5b7cfa" alt="Licence MIT">
  </a>
</p>

<p align="center">
  <a href="https://github.com/ZedjeK/Aria-Etabli/releases/latest"><strong>Télécharger</strong></a>
  · <a href="#installation">Installation</a>
  · <a href="#limites-à-connaître">Limites à connaître</a>
</p>

## Ce qu'il fait

Aria Etabli est un établi pour les modèles de langage au format GGUF : lire ce qu'un modèle contient, changer un
réglage sans toucher à ses poids (le nombre d'experts actifs), puis mesurer la vitesse et la qualité avant et après.

<p align="center">
  <img src="docs/capture.png" width="760"
    alt="La page « Courbe » d'Aria Etabli : réponses justes selon la vitesse, un point par nombre d'experts">
</p>

Aujourd'hui, l'appli sait **inspecter** un modèle : tu choisis un fichier GGUF (ou tu le déposes sur la fenêtre) et la
page « Inspecter » montre son architecture, ses blocs, ses experts (au total et actifs), son contexte, son tokenizer,
son template de chat, sa quantification et ses tenseurs. Chaque valeur d'architecture est donnée avec la clé du fichier
d'où elle vient. Le fichier n'est ouvert qu'en lecture.

Elle sait aussi **mesurer la vitesse** du modèle ouvert selon le nombre d'experts actifs : la page « Mesurer » lance un
`llama-server` par valeur, sans écrire le modèle, puis montre la lecture du prompt et la génération en jetons par
seconde, en tableau et en courbes.

La page « Qualité » dit ce que vaut le modèle ainsi réglé : il répond aux mêmes problèmes de calcul (jeu GSM8K) pour
chaque nombre d'experts, en conversation (avec son gabarit de chat) ou en complétion brute, et la part de réponses
justes s'affiche avec son intervalle à 95 %.

La page « Courbe » met les deux en regard : elle mesure la vitesse puis la qualité sur les mêmes nombres d'experts,
trace un point par nombre, et rejoue une courbe gardée avec exactement la même recette.

La page « Courbe » propose aussi de **ressortir le modèle** : d'après la courbe, elle retient le nombre d'experts
actifs le plus rapide dont la justesse reste à moins de 5 points de celle du fichier (la marge se règle), puis écrit
une copie du modèle avec ce réglage, dans le dossier que tu choisis. Seul le nombre d'experts actifs change dans
l'en-tête ; les poids sont recopiés tels quels, et l'original n'est jamais modifié.

## Avant de commencer

Windows 11, ou Windows 10 22H2, en 64 bits. L'appli ne demande rien d'autre à installer : WebView2, le moteur
d'affichage de Windows, y est déjà présent (s'il manque, voir « Si ça ne marche pas »). Pas de droits administrateur.

Pour mesurer, il faut aussi un moteur llama.cpp dans `%USERPROFILE%\.Aria\moteurs` (installé par une autre appli Aria),
et une carte graphique NVIDIA si tu veux des chiffres de carte graphique.

## Installation

1. Télécharge `Aria-Etabli-<version>.zip` depuis la page des versions.
2. Décompresse d'abord le zip en entier : clic droit, « Extraire tout ».
   Lancé depuis l'aperçu du zip dans l'Explorateur, l'exe ne s'installe pas : il
   te demande de décompresser d'abord.
3. Lance `Aria-Etabli.exe` depuis le dossier obtenu. L'appli s'installe avant
   de s'ouvrir :
   - **Installer** range l'exe et ses fichiers dans
     `%USERPROFILE%\.Aria-Etabli\programme`, garde la version précédente, puis
     relance l'appli depuis là. La case « Créer un raccourci sur le Bureau »,
     décochée d'office, ajoute un raccourci sur ton Bureau seulement ; un
     raccourci du même nom qui pointe vers un autre programme reste tel quel.
   - **Annuler** ferme l'appli sans rien installer.

   Le dossier décompressé ne sert plus ensuite : tu peux le supprimer.

Si Windows ou ton antivirus bloque l'exe, voir « Si ça ne marche pas ».

## Si ça ne marche pas

- **« WebView2 n'est pas installé »** : WebView2 est le moteur d'affichage de
  Windows qui dessine la fenêtre de l'appli. Il ne manque que rarement, sur
  certains Windows 10. L'appli propose d'ouvrir la page de Microsoft : installe
  « Microsoft Edge WebView2 Runtime », puis relance l'appli. La page :
  https://developer.microsoft.com/microsoft-edge/webview2/consumer/
- **« Windows a protégé votre ordinateur »** (SmartScreen) : l'exe n'est pas
  signé, et Windows se méfie d'un exe qu'il voit peu. Clique sur « Informations
  complémentaires », puis sur « Exécuter quand même ».
- **Le contrôle intelligent des applications bloque l'exe** : sur un PC où il
  est actif, Windows refuse un exe non signé, sans exception possible pour une
  seule appli. Tant qu'elle n'est pas signée, l'appli ne peut pas s'y lancer.
- **L'antivirus met l'exe en quarantaine** : un exe récent et non signé est
  parfois pris pour suspect. Vérifie d'abord qu'il vient de la page des versions
  de ce dépôt : l'empreinte du zip (`Get-FileHash`) doit être celle du fichier
  `.sha256` publié avec la version, et `gh attestation verify` confirme sa
  provenance (voir les notes de version). Restaure-le ensuite depuis la
  quarantaine, et signale le faux positif à l'éditeur de ton antivirus.
- **« Aria Etabli doit d'abord être décompressé »** : l'exe a été lancé depuis
  l'aperçu du zip, et l'Explorateur n'en a extrait que l'exe, sans les fichiers
  livrés à côté de lui. Ferme le message, décompresse le zip en entier (clic
  droit, « Extraire tout »), puis lance l'exe du dossier obtenu.

Pour signaler un problème : dans l'appli, page « Journal », bouton « Exporter le
diagnostic ». Le texte copié (version, Windows, réglages, dernières lignes du
journal) ne contient aucun secret, et le chemin de ton profil Windows y devient
`%USERPROFILE%`. Relis-le avant de le coller dans le formulaire de bug du dépôt :
des noms de fichiers que tu as choisis peuvent y figurer. L'appli n'envoie rien
elle-même.

## Premiers pas

Au premier lancement après l'installation, un assistant présente l'appli et règle l'essentiel ; il se rouvre depuis les
Paramètres.

1. Ouvre la page « Inspecter ».
2. Clique sur « Ouvrir un modèle » et choisis un fichier `.gguf`, ou dépose-le sur la fenêtre. Pour un modèle découpé,
   prends toutes ses parties d'un coup.
3. Lis la fiche du modèle ; les onglets donnent les tenseurs, les métadonnées et le template de chat.
4. Ouvre « Mesurer », choisis le moteur et les nombres d'experts, puis « Mesurer ». Compte quelques minutes ;
   « Annuler » arrête la série.
5. Ouvre « Qualité ». La première fois, télécharge le jeu (deux fichiers, environ 5 Mo). Choisis les nombres d'experts
   et le nombre de questions, puis « Évaluer ».
6. Ouvre « Courbe » et « Tracer la courbe » : vitesse et qualité d'un seul geste. « Rejouer à l'identique » reprend la
   recette d'une courbe gardée.
## Où sont tes données

Tout est dans `%USERPROFILE%\.Aria-Etabli` :

- `reglages.json` : tes réglages ;
- `journal.json` : les 500 dernières opérations ;
- `mesures\` : chaque série de mesures et d'évaluations, avec sa configuration complète (et les réponses du modèle) ;
- `jeux\` : le jeu de test, si tu l'as téléchargé ;
- `sauvegardes\` : une copie datée avant chaque modification, et la version précédente de l'appli ; une copie
  se restaure depuis la page « Journal », après une copie de l'état actuel ;
- `cache\` : données de l'interface et fichiers de travail, recréés au besoin ;
- `programme\` : l'appli installée.

Quand tu ressors un modèle, Etabli écrit dans le dossier que tu choisis les fichiers GGUF de la copie et une fiche
`.json` qui dit d'où elle vient (que des noms de fichiers). Pendant la copie, un dossier caché `.etabli-copie-…` y
existe ; il disparaît à la fin, et tu peux le supprimer s'il reste après une fermeture brutale.

Dans le dossier commun `%USERPROFILE%\.Aria`, Etabli note seulement quel moteur elle utilise (`usage.json`) et, le temps
d'une mesure, la mémoire de la carte qu'elle occupe.

Supprimer le dossier de données efface tes réglages et tes données : l'appli repart à neuf.
Pour retirer l'appli elle-même, passe d'abord par « Désinstaller » (voir plus bas).

## Désinstaller

Dans les paramètres, le panneau « Installation » a un bouton « Désinstaller ». Il
retire tout ce que l'appli a écrit hors de son dossier de données :

- le raccourci du Bureau, seulement s'il pointe vers l'appli ;
- les fichiers de l'appli dans `programme\`, une fois l'appli fermée ; ce que tu
  y as ajouté toi-même reste. Pour cela, l'appli laisse une copie de son exe
  dans `cache\` : elle part avec le dossier de données.

Tes données restent dans `%USERPROFILE%\.Aria-Etabli`, et l'appli te dit où
elles sont. La case « Supprimer aussi mes données », décochée d'office, efface
tout ce dossier : cela ne se récupère pas.

## Mises à jour

Au lancement, l'appli regarde s'il existe une nouvelle version : une seule
requête, vers la page des versions de ce dépôt sur GitHub, sans rien qui
t'identifie. Une case des paramètres coupe cette recherche.

Quand une version plus récente existe, un bandeau « Mise à jour disponible »
s'affiche en haut de la fenêtre ; « Voir » ouvre le détail et les notes de
version. Rien ne se télécharge ni ne s'installe sans ton clic sur « Installer la
mise à jour ». L'appli télécharge alors le zip de la version, vérifie sa taille
et son empreinte, garde ta version actuelle dans `sauvegardes\versions\`, met
la nouvelle à sa place et se relance.

Pour revenir à la version précédente : quitte l'appli, puis copie les fichiers
de `sauvegardes\versions\<version>\` à la place de ceux de l'appli.

## Sécurité

- **Droits** : l'appli se lance sans droits administrateur.
- **Connexions sortantes** : `api.github.com` pour chercher une mise à jour (si la case est cochée), puis `github.com`
  et son serveur de fichiers pour la télécharger, sur ton clic ; `raw.githubusercontent.com` pour le jeu de test, sur
  ton
  clic, à une version figée et vérifiée par empreinte SHA-256. Aucune autre, et aucune télémétrie.
- **Pendant une mesure** : le `llama-server` n'écoute que sur ta machine (`127.0.0.1`), exige une clé tirée au hasard
  pour ce seul lancement, et s'arrête avec l'appli, même fermée brutalement.- **Secrets** : Etabli n'en garde aucun.

Signature du code (code signing policy) : voir
[docs/POLITIQUE-SIGNATURE.md](docs/POLITIQUE-SIGNATURE.md).

Pour signaler une faille : voir [SECURITY.md](SECURITY.md).

## Limites à connaître

- La qualité se mesure sur des problèmes de calcul seulement ; elle ne dit rien du reste (écriture, code, langues).
  Ces scores ne se comparent pas aux scores publiés.
- La façon de questionner change beaucoup le résultat : un modèle conçu pour la conversation réussit nettement moins
  bien en « complétion brute ». Compare des réglages entre eux avec la même façon, et garde « Conversation » pour savoir
  ce que le modèle vaut à l'usage.
- Un réglage essayé dans « Mesurer » ou « Qualité » n'est pas enregistré dans le modèle ; « Ressortir le modèle » en
  écrit une copie qui le porte, et l'original reste inchangé.
- Une copie prend la taille du modèle entier : l'appli refuse si le disque n'a pas la place, et ne remplace jamais un
  fichier qui existe déjà : elle n'efface que ce qu'elle vient d'écrire. Elle ne copie qu'un modèle dont l'en-tête
  donne son nombre d'experts actifs comme un entier ; sinon elle refuse au lieu de deviner. Le choix retenu vaut pour
  ta machine et ta mesure, pas pour un autre moteur.
- La copie est relue (en-tête, tenseurs, métadonnées) et comparée à l'origine, mais pas octet par octet : un disque
  qui abîmerait les poids en silence ne serait pas vu.
- Une courbe n'associe qu'une vitesse et une qualité du même modèle, mesurées avec le même moteur sur la même machine.
  Rejouée, elle reprend la même recette ; les vitesses varient un peu d'une fois sur l'autre.
- Une vitesse dépend de ce qui occupe la carte à cet instant : compare des séries faites dans les mêmes conditions.
- Une moyenne dont les répétitions s'écartent de plus d'un quart est signalée comme non fiable : refais la mesure.
- La mesure lance l'exécutable du dossier commun, que tout programme de ton compte peut modifier ; et un fichier de
  modèle piégé pourrait viser une faille de llama.cpp. N'ouvre que des modèles dont tu connais l'origine.
- Format GGUF (versions 2 et 3) seulement ; les fichiers gros-boutistes (« big-endian ») ne sont pas lus.
- Un type de quantification inconnu de l'appli s'affiche « inconnu(N) » ; sa taille est alors déduite, pas calculée.
- Un modèle découpé en plusieurs fichiers (`…-00001-of-00002.gguf`) n'est compté en entier que si tu
  désignes toutes ses parties ensemble : Etabli ne va pas chercher les autres de lui-même. Elles doivent
  être dans le même dossier et garder leur nom d'origine. Avec la première partie seule,
  « Inspecter » et les séries de mesures ne notent que sa taille et ses paramètres,
  et le disent ; la mesure, elle, charge quand même tout le modèle.
- L'exe n'est pas signé : Windows (SmartScreen) peut avertir au premier lancement.
- Windows sur ARM : par émulation, sans garantie.
- Mises à jour : l'empreinte SHA-256 vérifie que le téléchargement est intact, pas d'où il vient. La provenance repose
  sur le compte GitHub de l'auteur, sur les releases immuables (une version publiée ne change plus) et sur
  l'attestation de provenance que GitHub enregistre pour chaque zip (`gh attestation verify`, voir les notes de
  version). Si le compte de l'auteur était compromis, une version piégée pourrait quand même être proposée.
- Si l'appli garde un jour un secret, la protection de Windows (DPAPI) ne l'isolera pas d'un autre programme lancé sous
  ton compte.
- Projet personnel, sans audit de sécurité indépendant.

## Provenance des composants

L'exe embarque Tauri et d'autres bibliothèques Rust, Svelte et deux polices. Le détail est dans
[LICENCES-TIERS.txt](LICENCES-TIERS.txt).

## Compiler soi-même

Il faut Rust, installé par [rustup](https://rustup.rs), et Node.js 24 (la version
exacte, celle de la CI, est dans `.node-version`). Puis, dans
le dossier du dépôt :

```powershell
rustup toolchain install
.\tools\tester.ps1
.\build.ps1
```

`rustup toolchain install` prend la version de Rust écrite dans
`rust-toolchain.toml`.

Pour le contrôle des dépendances Rust que fait aussi la CI (licences, failles
connues), installe cargo-deny : `cargo install cargo-deny --version 0.20.2 --locked`.
Sans lui, `tester.ps1` saute ce contrôle et le dit.

`tester.ps1` lance les contrôles et les tests de l'interface et du Rust ;
`build.ps1` construit l'exe dans `.work\sortie\`.

L'exe que tu compiles n'est pas identique, octet pour octet, à celui de la page
des versions : la compilation n'est pas reproductible. Pour compiler une version
publiée, pars de son tag (`git switch --detach vX.Y.Z`) ; le fichier
`BUILDINFO.txt` de son zip dit de quel commit elle vient. Pour vérifier l'exe
publié lui-même, compare l'empreinte du zip à son fichier `.sha256` et lance
`gh attestation verify` (voir « Si ça ne marche pas »).

Les compilations de Rust prennent vite plusieurs gigaoctets : `.\tools\nettoyer.ps1`
libère cette place (il montre ce qu'il supprimerait et demande ton accord ; la
compilation suivante sera plus longue).

## Structure

```text
appli/        l'exe Tauri : identité de l'appli et ses commandes, posées sur le socle partagé
  capabilities/   ce que la fenêtre principale a le droit d'appeler, en plus de ce que le socle autorise
metier/       le métier sans fenêtre : lecteur GGUF, inspecteur, vitesse et qualité, choix du réglage et copie du modèle, avec leurs tests
interface/    l'interface en Svelte et TypeScript (pages, dialogues, composants)
tools/        contrôles, version, zip de release
docs/         logo, fiche du projet, contrat, notes de version
build.ps1     construction de l'exe
```

Les règles communes à toutes les applis Aria (données, réseau, installation, mises
à jour, interface) sont dans [docs/CONTRAT.md](docs/CONTRAT.md), et le guide commun
(installer, mettre à jour, revenir en arrière, désinstaller) dans
[docs/GUIDE.md](docs/GUIDE.md). Le socle partagé
qui les tient (crate `aria-coeur` : dossier de données, réglages, journal, secrets,
installation, mises à jour, icône, désinstallation) vient du dépôt modèle, à la
version épinglée dans `appli/Cargo.toml`. Chaque semaine, le workflow « Monter le
socle » ouvre une PR quand une version plus récente est publiée.

## Licence

MIT : voir [LICENSE](LICENSE). Les composants embarqués gardent leur propre
licence : voir [LICENCES-TIERS.txt](LICENCES-TIERS.txt).
