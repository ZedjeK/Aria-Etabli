// Mise en mots des valeurs d'un modèle : des fonctions pures, testées sans fenêtre.
import { octetsLisibles } from 'aria-interface';
import type { Indique, Resume, Valeur } from './api';

/** Longueur d'une valeur montrée dans la liste des métadonnées. */
const LONGUEUR_VALEUR = 100;

/** Un entier avec ses séparateurs de milliers. */
export const entier = (n: number): string => n.toLocaleString('fr-FR');

/** Un nombre de paramètres, en milliards ou en millions. */
export function parametres(n: number): string {
  const avec = (v: number, decimales: number): string =>
    v.toLocaleString('fr-FR', { minimumFractionDigits: decimales, maximumFractionDigits: decimales });
  if (n >= 1e9) return `${avec(n / 1e9, 2)} milliards`;
  if (n >= 1e6) return `${avec(n / 1e6, 1)} millions`;
  return entier(n);
}

/** Une taille, précédée d'un tilde quand elle est déduite et non calculée. */
export const taille = (octets: number, exacte = true): string => `${exacte ? '' : '~'}${octetsLisibles(octets)}`;

/** Les bits par poids, à deux décimales ; un tiret sans paramètres. */
export const bits = (n: number | null): string =>
  n === null ? '–' : n.toLocaleString('fr-FR', { minimumFractionDigits: 2, maximumFractionDigits: 2 });

/** Une valeur de métadonnée sur une ligne, coupée si elle est longue. */
export function court(valeur: Valeur): string {
  let texte: string;
  if (typeof valeur === 'object') {
    const debut = valeur.apercu.map((v) => (typeof v === 'string' ? `« ${v} »` : String(v))).join(', ');
    const suite = valeur.nombre > valeur.apercu.length ? ', …' : '';
    texte = `[${entier(valeur.nombre)} × ${valeur.tableau}] ${debut}${suite}`;
  } else {
    texte = String(valeur);
  }
  texte = texte.replaceAll('\r', '\\r').replaceAll('\n', '\\n');
  return texte.length <= LONGUEUR_VALEUR ? texte : `${texte.slice(0, LONGUEUR_VALEUR - 1)}…`;
}

/** Une ligne de la fiche d'un modèle : ce qu'elle dit, et la clé du fichier d'où elle vient. */
export interface Ligne {
  nom: string;
  valeur: string;
  cle: string | null;
}

const ABSENT = 'non indiqué dans le fichier';

const indique = (nom: string, i: Indique): Ligne => ({
  nom,
  valeur: i.valeur === null ? ABSENT : entier(i.valeur),
  cle: i.cle,
});

/** Les lignes du résumé d'un modèle, dans l'ordre d'affichage. */
export function lignesDuResume(r: Resume): Ligne[] {
  const { general, architecture, experts, tokenizer, tenseurs } = r;
  const ligne = (nom: string, valeur: string, cle: string | null = null): Ligne => ({ nom, valeur, cle });
  const gabarit = tokenizer.template_de_chat;
  const autres = gabarit.autres_modeles.length ? ` ; autres : ${gabarit.autres_modeles.join(', ')}` : '';
  const vocabulaire =
    tokenizer.taille_vocabulaire === null ? 'vocabulaire absent' : `${entier(tokenizer.taille_vocabulaire)} jetons`;
  return [
    ligne('Nom', general.nom === null ? ABSENT : court(general.nom)),
    ligne('Architecture', general.architecture ?? ABSENT, general.architecture && 'general.architecture'),
    ...(general.etiquette_de_taille === null ? [] : [ligne('Étiquette', court(general.etiquette_de_taille))]),
    ligne(
      'Quantification',
      general.type_de_fichier?.nom ?? ABSENT,
      general.type_de_fichier && 'general.file_type',
    ),
    ligne('Paramètres', `${parametres(tenseurs.parametres)} (somme des tenseurs)`),
    ligne(
      'Poids',
      `${taille(tenseurs.octets, tenseurs.octets_exacts)}, ${bits(tenseurs.bits_par_poids)} bits par poids`,
    ),
    indique('Blocs', architecture.blocs),
    indique('Contexte', architecture.contexte),
    indique('Embedding', architecture.dimension_embedding),
    ...(experts.moe
      ? [
          indique('Experts au total', experts.totaux),
          indique('Experts actifs', experts.actifs),
          indique('Experts partagés', experts.partages),
        ]
      : [ligne('Experts', 'aucun : modèle dense')]),
    ligne('Tokenizer', `${tokenizer.modele ?? ABSENT}, ${vocabulaire}`),
    ligne(
      'Template de chat',
      gabarit.present ? `présent, ${entier(gabarit.caracteres)} caractères${autres}` : `absent${autres}`,
    ),
  ];
}

/** Le template de chat du fichier, ou rien. */
export function template(r: Resume): string | null {
  const valeur = r.metadonnees['tokenizer.chat_template'];
  return typeof valeur === 'string' ? valeur : null;
}
