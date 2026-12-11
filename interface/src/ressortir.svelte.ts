// Ressortir un modèle depuis une courbe : le réglage proposé, le dossier choisi, l'aperçu de la copie, puis l'écriture.
// Rien n'est écrit tant que l'utilisateur n'a pas cliqué ; l'aperçu et l'écriture sont revérifiés côté Rust.
import { choisirDossier, messageErreur } from 'aria-interface';
import {
  apercuCopie,
  proposerReglage,
  ressortirModele,
  type ApercuCopie,
  type Choix,
  type CopieEcrite,
} from './api';

/** La baisse de justesse admise par défaut, en points (metier\src\choix.rs). */
export const MARGE_DEFAUT = 5;
/** La plus grande marge qu'on peut demander. */
export const MARGE_MAX = 50;

/** Une taille en Go décimaux, avec la virgule française : « 27,0 Go ». */
export const go = (octets: number): string =>
  `${(octets / 1e9).toLocaleString('fr-FR', { minimumFractionDigits: 1, maximumFractionDigits: 1 })} Go`;

/** La marge saisie est-elle utilisable ? Un champ vidé donne `undefined` ou `NaN`. */
export const margeValide = (marge: unknown): marge is number =>
  typeof marge === 'number' && Number.isFinite(marge) && marge >= 0 && marge <= MARGE_MAX;

/** Le disque a-t-il la place ? `null` quand Windows ne l'a pas dite : le Rust tranchera. */
export const placeSuffisante = (apercu: ApercuCopie): boolean | null =>
  apercu.place_libre === null ? null : apercu.place_libre >= apercu.besoin;

class Ressortir {
  marge = $state<number>(MARGE_DEFAUT);
  choix = $state.raw<Choix | null>(null);
  /** Le nombre d'experts de la copie ; `null` tant que rien n'est retenu. */
  experts = $state<number | null>(null);
  dossier = $state<string | null>(null);
  apercu = $state.raw<ApercuCopie | null>(null);
  erreur = $state<string | null>(null);
  enCours = $state(false);
  ecrite = $state.raw<CopieEcrite | null>(null);
  annulee = $state(false);
  /** Seule la dernière demande compte : une réponse plus lente, demandée avant, ne l'écrase pas. */
  #demande = 0;

  /** Demande à Rust le réglage que la courbe justifie avec la marge saisie, et le retient s'il change le modèle. */
  async proposer(date: string, natif: number, chemins: readonly string[]): Promise<void> {
    const demande = ++this.#demande;
    this.ecrite = null;
    this.annulee = false;
    this.erreur = null;
    if (!margeValide(this.marge)) {
      this.choix = null;
      this.erreur = `La marge est un nombre de points entre 0 et ${MARGE_MAX}.`;
      return;
    }
    try {
      const choix = await proposerReglage(date, natif, this.marge);
      if (demande !== this.#demande) return;
      this.choix = choix;
      this.experts = choix.experts === choix.natif ? null : choix.experts;
    } catch (e: unknown) {
      if (demande !== this.#demande) return;
      this.choix = null;
      this.experts = null;
      this.erreur = messageErreur(e);
    }
    if (demande === this.#demande) await this.verifier(chemins);
  }

  /** Retient un autre nombre d'experts que celui qui est proposé. */
  async retenir(experts: number | null, chemins: readonly string[]): Promise<void> {
    this.experts = experts;
    this.ecrite = null;
    this.annulee = false;
    await this.verifier(chemins);
  }

  /** La fenêtre « Choisir un dossier » de Windows, puis l'aperçu de la copie dedans. */
  async choisirLeDossier(chemins: readonly string[]): Promise<void> {
    try {
      const dossier = await choisirDossier('Dossier de la copie');
      if (dossier === null) return;
      this.dossier = dossier;
      this.ecrite = null;
      this.annulee = false;
      await this.verifier(chemins);
    } catch (e: unknown) {
      this.erreur = messageErreur(e);
    }
  }

  /** Ce que la copie écrirait : sa taille, ses noms, la place du disque. Un refus (nom déjà pris…) se dit ici. */
  async verifier(chemins: readonly string[]): Promise<void> {
    const demande = ++this.#demande;
    this.apercu = null;
    if (this.dossier === null || this.experts === null) return;
    try {
      const apercu = await apercuCopie(chemins, this.dossier, this.experts);
      if (demande !== this.#demande) return;
      this.apercu = apercu;
      this.erreur = null;
    } catch (e: unknown) {
      if (demande !== this.#demande) return;
      this.erreur = messageErreur(e);
    }
  }

  /** La copie peut-elle partir ? */
  get prete(): boolean {
    return (
      !this.enCours &&
      this.apercu !== null &&
      this.dossier !== null &&
      this.experts !== null &&
      placeSuffisante(this.apercu) !== false &&
      this.ecrite === null
    );
  }

  /** Écrit la copie. Rien ne part sans aperçu valable ; l'annulation ne laisse rien. */
  async ecrire(chemins: readonly string[], date: string): Promise<void> {
    if (!this.prete || this.dossier === null || this.experts === null) return;
    this.enCours = true;
    this.erreur = null;
    this.annulee = false;
    try {
      const ecrite = await ressortirModele(chemins, this.dossier, this.experts, date, this.marge);
      this.ecrite = ecrite;
      this.annulee = ecrite === null;
    } catch (e: unknown) {
      this.erreur = messageErreur(e);
    } finally {
      this.enCours = false;
    }
  }
}

export { Ressortir };
