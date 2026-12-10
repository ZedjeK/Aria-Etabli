// Les courbes qualité contre vitesse : les relire, en tracer une nouvelle, en rejouer une. Tracer enchaîne la mesure
// de vitesse puis celle de qualité sur les mêmes nombres d'experts.
import { messageErreur } from 'aria-interface';
import { listerCourbes, type Compromis, type MoteurInstalle, type Options, type Mode } from './api';
import { evaluation } from './evaluation.svelte';
import { vitesses } from './vitesse.svelte';

/** Ce qu'il faut pour tracer une courbe, ou en rejouer une. */
export interface Recette {
  valeurs: number[];
  repetitions: number;
  prompt: number;
  generation: number;
  couchesGpu: number | null;
  expertsCpu: number | null;
  questions: number;
  mode: Mode;
}

/** La recette qu'une courbe gardée porte, pour la rejouer à l'identique. */
export const recetteDe = (c: Compromis): Recette => ({
  valeurs: c.valeurs,
  repetitions: c.vitesse.repetitions,
  prompt: c.vitesse.prompt,
  generation: c.vitesse.generation,
  couchesGpu: c.vitesse.couches_gpu,
  expertsCpu: c.vitesse.experts_cpu,
  questions: c.qualite.questions,
  mode: c.qualite.mode,
});

/** Le modèle ouvert est-il celui de la courbe ? Même nom de fichier et même taille. */
export function memeModele(chemin: string, taille: number, c: Compromis): boolean {
  const nom = chemin.split(/[\\/]/).at(-1);
  return nom === c.modele.fichier && taille === c.modele.taille_octets;
}

const optionsDe = (r: Recette): Options => ({
  couchesGpu: r.couchesGpu,
  expertsCpu: r.expertsCpu,
  contexte: Math.max(4096, r.prompt + r.generation + 16),
  prompt: r.prompt,
  generation: r.generation,
  repetitions: r.repetitions,
  echauffement: 1,
});

class Courbes {
  liste = $state.raw<Compromis[]>([]);
  erreur = $state<string | null>(null);
  enCours = $state(false);

  async lire(): Promise<void> {
    try {
      this.liste = await listerCourbes();
    } catch (e: unknown) {
      this.erreur = messageErreur(e);
    }
  }

  /** La vitesse, puis la qualité ; une panne ou une annulation de la première arrête là. */
  async tracer(chemins: readonly string[], moteur: MoteurInstalle, recette: Recette): Promise<void> {
    if (this.enCours || vitesses.enCours || evaluation.enCours) return;
    this.enCours = true;
    this.erreur = null;
    try {
      await vitesses.mesurer(chemins, moteur, optionsDe(recette), recette.valeurs);
      if (vitesses.erreur !== null || vitesses.serie === null || vitesses.serie.annulee) {
        this.erreur = vitesses.erreur ?? 'Courbe annulée : la qualité n’a pas été mesurée.';
        return;
      }
      await evaluation.evaluer(chemins, moteur, recette.valeurs, recette.questions, recette.mode);
      this.erreur = evaluation.erreur;
      await this.lire();
    } finally {
      this.enCours = false;
    }
  }
}

export const courbes = new Courbes();
