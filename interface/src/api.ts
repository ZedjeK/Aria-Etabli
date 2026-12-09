// Les commandes Rust de l'appli que l'interface peut appeler (appli\src\commandes.rs), avec leurs types. Celles du
// socle viennent du paquet aria-interface. Une commande ajoutée ici doit aussi l'être dans appli\build.rs et dans
// appli\capabilities\principale.json. Les types sont le miroir de metier\src\inspecteur.rs.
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
    chemin: string;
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

/** Inspecte un fichier GGUF que l'utilisateur vient de désigner. Lecture seule. */
export const inspecter = (chemin: string): Promise<Resume> => invoke<Resume>('inspecter', { chemin });
