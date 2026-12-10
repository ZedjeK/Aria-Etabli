// La mesure de vitesse en cours et la dernière série. Hors de la page : aller au Journal pendant une mesure ne la
// perd pas.
import { messageErreur } from 'aria-interface';
import { mesurerVitesse, moteursInstalles, type MoteurInstalle, type Options, type Serie } from './api';

class Vitesses {
  moteurs = $state.raw<MoteurInstalle[] | null>(null);
  serie = $state.raw<Serie | null>(null);
  /** Le fichier du modèle mesuré par la dernière série. */
  modele = $state<string | null>(null);
  erreur = $state<string | null>(null);
  enCours = $state(false);

  /** Relit les moteurs partagés installés. */
  async chercherMoteurs(): Promise<void> {
    try {
      this.moteurs = await moteursInstalles();
    } catch (e: unknown) {
      this.moteurs = [];
      this.erreur = messageErreur(e);
    }
  }

  /** Lance une série ; sans effet si une autre tourne déjà. */
  async mesurer(chemins: readonly string[], moteur: MoteurInstalle, options: Options, valeurs: number[]): Promise<void> {
    if (this.enCours) return;
    this.enCours = true;
    this.erreur = null;
    this.serie = null;
    this.modele = chemins[0] ?? null;
    try {
      this.serie = await mesurerVitesse(chemins, moteur, options, valeurs);
      this.erreur = this.serie.erreur;
    } catch (e: unknown) {
      this.erreur = messageErreur(e);
    } finally {
      this.enCours = false;
    }
  }
}

export const vitesses = new Vitesses();
