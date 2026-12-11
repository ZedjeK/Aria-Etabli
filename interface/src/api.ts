// Les commandes Rust de l'appli que l'interface peut appeler (appli\src\commandes.rs), avec leurs types. Celles du
// socle viennent du paquet aria-interface. Une commande ajoutée ici doit aussi l'être dans appli\build.rs et dans
// appli\capabilities\principale.json. Les types sont le miroir de metier\src : inspecteur.rs, mesure.rs, qualite.rs.
import { invoke } from '@tauri-apps/api/core';

/** La valeur d'une clé de métadonnées ; un tableau n'en donne qu'un aperçu. */
export type Valeur = number | boolean | string | Tableau;

/** Un tableau de métadonnées : le type de ses éléments, leur nombre, et les premiers. */
export interface Tableau {
  tableau: string;
  nombre: number;
  apercu: Valeur[];
}

/** Un nombre lu dans le fichier, avec la clé d'où il vient. */
export interface Indique {
  valeur: number | null;
  cle: string | null;
}

/** Les tenseurs d'un même type, totalisés. */
export interface LigneType {
  type: string;
  id: number;
  nombre: number;
  parametres: number;
  octets: number;
  /** Faux quand la taille est déduite des décalages. */
  exacts: boolean;
  bits_par_poids: number | null;
}

/** Des blocs qui ont le même ensemble de tenseurs. */
export interface Classe {
  blocs: string;
  nombre: number;
  tenseurs: string[];
}

/** Ce que l'inspecteur dit d'un fichier GGUF. */
export interface Resume {
  fichier: {
    /** Le fichier ouvert ; pour un modèle découpé réuni, sa première partie. */
    chemin: string;
    /** Tous les fichiers lus, la première partie d'abord ; à redonner tels quels aux mesures. */
    parties: string[];
    /** La taille de tous les fichiers lus. */
    taille_octets: number;
    version_gguf: number;
    alignement: number;
    debut_donnees: number;
  };
  general: {
    nom: Valeur | null;
    architecture: string | null;
    prefixe_des_cles: string | null;
    etiquette_de_taille: Valeur | null;
    type_de_fichier: { id: number; nom: string } | null;
  };
  architecture: {
    blocs: Indique;
    contexte: Indique;
    dimension_embedding: Indique;
  };
  experts: {
    moe: boolean;
    totaux: Indique;
    actifs: Indique;
    partages: Indique;
  };
  tokenizer: {
    modele: string | null;
    taille_vocabulaire: number | null;
    template_de_chat: { present: boolean; caracteres: number; autres_modeles: string[] };
  };
  tenseurs: {
    nombre: number;
    parametres: number;
    octets: number;
    octets_exacts: boolean;
    bits_par_poids: number | null;
    par_type: LigneType[];
  };
  blocs: {
    nombre_dans_les_tenseurs: number;
    classes: Classe[];
    hors_blocs: string[];
  };
  metadonnees: Record<string, Valeur>;
  avertissements: string[];
}

/** Inspecte les fichiers que l'utilisateur vient de désigner : un modèle, ou toutes ses parties. Lecture seule. */
export const inspecter = (chemins: readonly string[]): Promise<Resume> => invoke<Resume>('inspecter', { chemins });

/** Un moteur partagé installé, que la mesure sait piloter. */
export interface MoteurInstalle {
  nom: string;
  version: string;
}

/** Les réglages d'une mesure ; un champ absent ou nul laisse le moteur choisir. */
export interface Options {
  couchesGpu: number | null;
  expertsCpu: number | null;
  contexte: number;
  prompt: number;
  generation: number;
  repetitions: number;
  echauffement: number;
}

/** Une vitesse, en jetons par seconde. */
export interface Vitesse {
  moyenne: number;
  ecart_type: number;
  echantillons: number[];
}

/** La mesure d'un nombre d'experts actifs ; `experts_actifs` est nul pour un modèle dense. */
export interface Resultat {
  date: string;
  configuration: {
    moteur: { nom: string; version: string; build_info: string | null; carte_graphique: string | null };
    reglages: { experts_actifs: number | null; prompt_jetons: number; generation_jetons: number };
  };
  lecture: Vitesse;
  generation: Vitesse;
  jetons_lus: number;
  avertissements: string[];
}

/** Une série de mesures ; une panne ou une annulation garde ce qui a déjà été mesuré. */
export interface Serie<R = Resultat> {
  resultats: R[];
  erreur: string | null;
  annulee: boolean;
  avertissements: string[];
  /** Où la série est gardée, avec sa configuration complète. */
  fichier: string | null;
}

/** Les moteurs partagés installés. */
export const moteursInstalles = (): Promise<MoteurInstalle[]> => invoke<MoteurInstalle[]>('moteurs_installes');

/** Mesure la vitesse d'un modèle désigné, pour chaque nombre d'experts actifs ; liste vide pour un modèle dense. */
export const mesurerVitesse = (
  chemins: readonly string[],
  moteur: MoteurInstalle,
  options: Options,
  valeurs: number[],
): Promise<Serie> =>
  invoke<Serie>('mesurer_vitesse', { chemins, moteur: moteur.nom, version: moteur.version, options, valeurs });

/** Un fichier du jeu de test, et s'il est là et conforme. */
export interface EtatFichier {
  nom: string;
  taille: number;
  present: boolean;
}

/** Ce qu'on sait du jeu GSM8K avant tout téléchargement. */
export interface EtatJeu {
  fichiers: EtatFichier[];
  dossier: string;
  commit: string;
}

/** Une proportion de bonnes réponses et son intervalle de Wilson à 95 %. */
export interface Score {
  bonnes: number;
  total: number;
  proportion: number;
  wilson_bas: number;
  wilson_haut: number;
}

/** La façon de questionner : avec le gabarit de chat du modèle, ou en complétion brute. */
export type Mode = 'chat' | 'brut';

/** La qualité mesurée pour un nombre d'experts actifs ; les réponses sont dans le fichier gardé. */
export interface ResultatQualite {
  date: string;
  configuration: {
    moteur: { nom: string; version: string; carte_graphique: string | null };
    reglages: { experts_actifs: number | null };
    protocole: { mode: Mode };
    questions: number;
  };
  strict: Score;
  flexible: Score;
}

/** Le jeu GSM8K est-il là ? Aucune connexion. */
export const etatJeu = (): Promise<EtatJeu> => invoke<EtatJeu>('etat_jeu');

/** Télécharge ce qui manque du jeu, et le vérifie. */
export const telechargerJeu = (): Promise<EtatJeu> => invoke<EtatJeu>('telecharger_jeu');

/** Évalue un modèle désigné sur les mêmes questions, pour chaque nombre d'experts actifs. */
export const mesurerQualite = (
  chemins: readonly string[],
  moteur: MoteurInstalle,
  valeurs: number[],
  questions: number,
  mode: Mode,
): Promise<Serie<ResultatQualite>> =>
  invoke<Serie<ResultatQualite>>('mesurer_qualite', {
    chemins,
    moteur: moteur.nom,
    version: moteur.version,
    epreuve: { valeurs, questions, mode },
  });

/** Un point d'une courbe : la génération en jetons par seconde, les réponses justes en %. */
export interface PointCompromis {
  experts: number;
  vitesse: number;
  vitesse_bas: number;
  vitesse_haut: number;
  /** Répétitions la plus lente et la plus rapide, quand elles divergent trop pour que `vitesse` soit fiable. */
  vitesse_etendue: [number, number] | null;
  justesse: number;
  justesse_bas: number;
  justesse_haut: number;
}

/** Une courbe qualité contre vitesse tirée des séries gardées, avec la recette qui la rejoue. */
export interface Compromis {
  /** Date de la série de qualité. */
  date: string;
  date_vitesse: string;
  modele: { fichier: string; taille_octets: number; parametres: number };
  moteur: { nom: string; version: string; build_info: string | null; carte_graphique: string | null };
  points: PointCompromis[];
  /** Les nombres d'experts, dans l'ordre mesuré. */
  valeurs: number[];
  vitesse: {
    repetitions: number;
    prompt: number;
    generation: number;
    couches_gpu: number | null;
    experts_cpu: number | null;
  };
  qualite: { questions: number; mode: Mode };
}

/** Les courbes que les séries gardées permettent de tracer, la plus récente d'abord. */
export const listerCourbes = (): Promise<Compromis[]> => invoke<Compromis[]>('lister_courbes');

/** Le réglage qu'une courbe justifie, et ce qui le justifie (metier\src\choix.rs). */
export interface Choix {
  /** Le nombre d'experts actifs retenu. */
  experts: number;
  /** Le nombre d'experts du fichier d'origine. */
  natif: number;
  vitesse: number;
  vitesse_natif: number;
  justesse: number;
  justesse_natif: number;
  /** La baisse de justesse admise, en points. */
  marge: number;
  /** Les nombres d'experts écartés pour une vitesse instable. */
  ecartes: number[];
  /** Une phrase : ce qui est retenu, et pourquoi. */
  raison: string;
}

/** Ce qu'une copie du modèle écrirait, avant de rien écrire (appli\src\ressortir.rs). */
export interface ApercuCopie {
  cle: string;
  natif: number;
  experts: number;
  /** Les noms des fichiers qui seraient créés, la fiche comprise. */
  fichiers: string[];
  octets: number;
  /** La place libre qu'il faut, marge comprise. */
  besoin: number;
  /** La place libre du disque, si Windows la dit. */
  place_libre: number | null;
}

/** Ce qu'une copie réussie a écrit. */
export interface CopieEcrite {
  fichiers: string[];
  fiche: string;
  octets: number;
}

/** Le plus rapide dont la justesse reste à moins de `marge` points de celle du nombre d'experts du fichier. */
export const proposerReglage = (date: string, natif: number, marge: number): Promise<Choix> =>
  invoke<Choix>('proposer_reglage', { date, natif, marge });

/** Ce que la copie écrirait dans ce dossier, sans rien écrire. */
export const apercuCopie = (chemins: readonly string[], dossier: string, experts: number): Promise<ApercuCopie> =>
  invoke<ApercuCopie>('apercu_copie', { chemins, dossier, experts });

/** Écrit la copie du modèle avec ce nombre d'experts actifs ; null si l'utilisateur annule (rien ne reste écrit). */
export const ressortirModele = (
  chemins: readonly string[],
  dossier: string,
  experts: number,
  courbe: string | null,
  marge: number,
): Promise<CopieEcrite | null> =>
  invoke<CopieEcrite | null>('ressortir_modele', { chemins, dossier, experts, courbe, marge });
