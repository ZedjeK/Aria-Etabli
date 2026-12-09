// Le modèle ouvert. Il vit hors de la page : aller au Journal et revenir ne le referme pas.
import { choisirFichiers, messageErreur } from 'aria-interface';
import { inspecter, type Resume } from './api';

class ModeleOuvert {
  /** La synthèse du dernier fichier lu. Remplacée en entier, jamais modifiée. */
  resume = $state.raw<Resume | null>(null);
  /** Pourquoi le dernier fichier désigné n'a pas été lu. */
  erreur = $state<string | null>(null);
  chargement = $state(false);
  /** Seule la dernière demande compte : une lecture plus lente, demandée avant, ne l'écrase pas. */
  #demande = 0;

  /** Lit un fichier désigné par l'utilisateur. */
  async ouvrir(chemin: string): Promise<void> {
    const demande = ++this.#demande;
    this.chargement = true;
    this.erreur = null;
    try {
      const resume = await inspecter(chemin);
      if (demande === this.#demande) this.resume = resume;
    } catch (e: unknown) {
      if (demande !== this.#demande) return;
      this.resume = null;
      this.erreur = messageErreur(e);
    } finally {
      if (demande === this.#demande) this.chargement = false;
    }
  }

  /** La fenêtre « Ouvrir » de Windows, puis la lecture du fichier choisi. */
  async choisir(): Promise<void> {
    try {
      const [chemin] = await choisirFichiers({
        titre: 'Ouvrir un modèle',
        filtres: [{ nom: 'Modèles GGUF', extensions: ['gguf'] }],
      });
      if (chemin !== undefined) await this.ouvrir(chemin);
    } catch (e: unknown) {
      this.erreur = messageErreur(e);
    }
  }
}

export const modele = new ModeleOuvert();
