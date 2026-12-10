// Le jeu de test et la dernière évaluation de qualité. Hors de la page : aller au Journal ne les perd pas.
import { messageErreur } from 'aria-interface';
import {
  etatJeu,
  mesurerQualite,
  telechargerJeu,
  type EtatJeu,
  type Mode,
  type MoteurInstalle,
  type ResultatQualite,
  type Serie,
} from './api';

class Evaluation {
  jeu = $state.raw<EtatJeu | null>(null);
  serie = $state.raw<Serie<ResultatQualite> | null>(null);
  /** Le fichier du modèle évalué par la dernière série. */
  modele = $state<string | null>(null);
  erreur = $state<string | null>(null);
  enCours = $state(false);
  telechargement = $state(false);

  /** Le jeu est complet et conforme. */
  get pret(): boolean {
    return this.jeu !== null && this.jeu.fichiers.every((f) => f.present);
  }

  async lireJeu(): Promise<void> {
    try {
      this.jeu = await etatJeu();
    } catch (e: unknown) {
      this.erreur = messageErreur(e);
    }
  }

  /** Seulement sur un clic : rien ne se télécharge de soi-même. */
  async telecharger(): Promise<void> {
    if (this.telechargement) return;
    this.telechargement = true;
    this.erreur = null;
    try {
      this.jeu = await telechargerJeu();
    } catch (e: unknown) {
      this.erreur = messageErreur(e);
    } finally {
      this.telechargement = false;
    }
  }

  /** Lance une série ; sans effet si une autre tourne déjà. */
  async evaluer(
    chemins: readonly string[],
    moteur: MoteurInstalle,
    valeurs: number[],
    questions: number,
    mode: Mode,
  ): Promise<void> {
    if (this.enCours) return;
    this.enCours = true;
    this.erreur = null;
    this.serie = null;
    this.modele = chemins[0] ?? null;
    try {
      this.serie = await mesurerQualite(chemins, moteur, valeurs, questions, mode);
      this.erreur = this.serie.erreur;
    } catch (e: unknown) {
      this.erreur = messageErreur(e);
    } finally {
      this.enCours = false;
    }
  }
}

export const evaluation = new Evaluation();
