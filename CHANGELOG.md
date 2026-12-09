# Journal des versions

Un bloc par version, le plus récent en haut. Les notes complètes d'une version
sont dans `docs/releases/`.

## Non publié

### Ajouté

- Aria Etabli repart sur le socle commun des applis Aria (Rust, Tauri, Svelte) : une fenêtre, l'installation dans ton
  profil, les mises à jour proposées, le journal, les paramètres et un fond animé de « cases-experts ».
- Page « Inspecter » : désigner un fichier GGUF (« Ouvrir » ou glisser-déposer) et voir son architecture, ses blocs,
  ses experts, son contexte, son tokenizer, son template de chat, sa quantification et ses tenseurs. Lecture seule.
- Page « Mesurer » : la vitesse du modèle selon le nombre d'experts actifs, un `llama-server` par valeur sur la boucle
  locale, sans écrire le modèle ; tableau, courbes, et séries gardées avec leur configuration complète.### Retiré

- La première ébauche en Python (inspecteur GGUF, mesure de vitesse, jeu de test GSM8K), jamais publiée. Ses fonctions
  reviennent une à une sur le nouveau socle (l'inspecteur et la mesure de vitesse sont là) ; le code reste dans l'historique, au commit `d29ce83`.
