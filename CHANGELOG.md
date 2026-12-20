# Journal des versions

Un bloc par version, le plus récent en haut. Les notes complètes d'une version
sont dans `docs/releases/`.

## Non publié

### Modifié

- Socle 2.17.0 : « Annuler » à la proposition d'installation ne laisse plus rien dans tes données, et un exe renommé par
  le navigateur (avec « (1) ») propose l'installation. Un téléchargement qui ne reçoit plus rien pendant 20 secondes
  est coupé et peut être annulé. Deux réglages changés en même temps ne s'effacent plus. La saisie d'un raccourci suit
  la disposition du clavier. L'export du diagnostic masque aussi le nom de ton compte Windows quand il est écrit dans
  un chemin des réglages. Un nom de périphérique de Windows (`CON`, `NUL`…) n'est jamais accepté comme fichier.
  WebView2 ne consulte plus SmartScreen ni le correcteur orthographique.

## 0.3.0

### Ajouté

- Page « Courbe » : « Ressortir le modèle ». D'après la courbe gardée, l'appli propose le nombre d'experts actifs le
  plus rapide dont la justesse reste à moins de N points (5 par défaut, réglable) de celle du fichier, puis écrit une
  copie du GGUF avec ce réglage dans le dossier que tu choisis. Seul l'en-tête change : la copie est relue et comparée
  à l'origine, ne remplace aucun fichier et ne laisse rien si elle est annulée. Un modèle découpé est copié en entier
  (#42). Pendant une copie, les mesures et la mise à jour attendent.

### Modifié

- Socle 2.10.0 : une page s'ouvre toujours en haut, les chemins longs passent à la ligne, la barre du haut, les
  dialogues et le Journal tiennent dans la fenêtre jusqu'à 900 × 600, et « Vérifier maintenant » apparaît dans les
  Paramètres. Une recherche de mise à jour qui échoue hors ligne se note au Journal sans rien montrer.

## 0.2.0

### Ajouté

- Un modèle découpé s'ouvre avec toutes ses parties, choisies ou déposées ensemble : « Inspecter », « Mesurer »,
  « Qualité » et « Courbe » portent alors sur le modèle entier.

### Modifié

- Socle 2.7.0 : la cartouche du menu est plus grande, un fichier désigné est aussi vérifié sur le disque (liens et
  jonctions suivis), et `Aria-Etabli.exe --quitter` ferme l'appli ouverte.
- Désigner plusieurs modèles différents à la fois est refusé ; avant, un dépôt n'ouvrait que le premier.
- Une courbe gardée d'un modèle découpé, mesurée avec sa seule première partie, se rejoue en ouvrant cette partie
  seule.

### Corrigé

- Page « Inspecter » : un modèle découpé ouvert par un seul de ses fichiers est signalé, sur tous les onglets. Les
  totaux affichés ne comptent alors que lui (#28).
- Pages « Mesurer » et « Courbe » : quand les répétitions d'une mesure de vitesse s'écartent de plus d'un quart, la
  moyenne est signalée comme non fiable, avec la plus lente et la plus rapide, y compris sur les courbes déjà gardées
  (#31).
- Page « Mesurer » : le survol d'un point des courbes redonne le nombre d'experts, la vitesse et son écart (#33).
- Courbes : l'étiquette d'un point au sommet n'est plus coupée. Page « Inspecter » : le titre et le sous-titre
  respirent comme sur les autres pages (#35).

## 0.1.0

### Ajouté

- Aria Etabli repart sur le socle commun des applis Aria (Rust, Tauri, Svelte) : une fenêtre, l'installation dans ton
  profil, les mises à jour proposées, le journal, les paramètres et un fond animé de « cases-experts ».
- Page « Inspecter » : désigner un fichier GGUF (« Ouvrir » ou glisser-déposer) et voir son architecture, ses blocs,
  ses experts, son contexte, son tokenizer, son template de chat, sa quantification et ses tenseurs. Lecture seule.
- Page « Mesurer » : la vitesse du modèle selon le nombre d'experts actifs, un `llama-server` par valeur sur la boucle
  locale, sans écrire le modèle ; tableau, courbes, et séries gardées avec leur configuration complète.
- Page « Qualité » : la part de réponses justes sur GSM8K selon le nombre d'experts, avec son intervalle à 95 %, en
  conversation (gabarit de chat du modèle) ou en complétion brute. Le jeu se télécharge sur demande, vérifié par
  empreinte.
- Page « Courbe » : qualité contre vitesse selon le nombre d'experts, tracée en un geste et rejouable avec la même
  recette.
### Retiré

- La première ébauche en Python (inspecteur GGUF, mesure de vitesse, jeu de test GSM8K), jamais publiée. L'inspecteur,
  la mesure de vitesse et celle de qualité sont réécrits sur le nouveau socle ; l'ancien code reste dans l'historique,
  au commit `d29ce83`.
