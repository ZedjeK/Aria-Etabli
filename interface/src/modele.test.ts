import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { Resume } from './api';

const commande = vi.hoisted(() => ({ inspecter: vi.fn(), choisir: vi.fn() }));

vi.mock('./api', () => ({ inspecter: commande.inspecter }));
vi.mock('aria-interface', () => ({
  choisirFichiers: commande.choisir,
  messageErreur: (e: unknown): string => String(e),
}));

import { modele } from './modele.svelte';

/** Une synthèse reconnaissable à son chemin : le reste n'est pas lu ici. */
const synthese = (chemin: string): Partial<Resume> => ({
  fichier: { chemin, parties: [chemin], taille_octets: 0, version_gguf: 3, alignement: 32, debut_donnees: 0 },
});

describe('le modèle ouvert', () => {
  beforeEach(() => {
    commande.inspecter.mockReset();
    commande.choisir.mockReset();
  });

  it("garde le dernier fichier demandé, même si une lecture d'avant finit après", async () => {
    let finir: (r: Partial<Resume>) => void = () => undefined;
    commande.inspecter.mockImplementationOnce(() => new Promise((ok) => (finir = ok)));
    commande.inspecter.mockResolvedValueOnce(synthese('second'));
    const premier = modele.ouvrir(['premier']);
    await modele.ouvrir(['second']);
    finir(synthese('premier'));
    await premier;
    expect(modele.resume?.fichier.chemin).toBe('second');
    expect(modele.chargement).toBe(false);
  });

  it("dit pourquoi un fichier n'est pas lu, et retire la fiche d'avant", async () => {
    commande.inspecter.mockResolvedValueOnce(synthese('bon'));
    await modele.ouvrir(['bon']);
    commande.inspecter.mockRejectedValueOnce('signature « GGUF » absente');
    await modele.ouvrir(['faux']);
    expect(modele.resume).toBeNull();
    expect(modele.erreur).toContain('GGUF');
  });

  it("ne lit rien quand la fenêtre « Ouvrir » est annulée", async () => {
    commande.choisir.mockResolvedValueOnce([]);
    await modele.choisir();
    expect(commande.inspecter).not.toHaveBeenCalled();
  });

  it("donne à lire tous les fichiers choisis, pour réunir un modèle découpé", async () => {
    commande.choisir.mockResolvedValueOnce(['m-00001-of-00002.gguf', 'm-00002-of-00002.gguf']);
    commande.inspecter.mockResolvedValueOnce(synthese('m-00001-of-00002.gguf'));
    await modele.choisir();
    expect(commande.choisir).toHaveBeenCalledWith(expect.objectContaining({ plusieurs: true }));
    expect(commande.inspecter).toHaveBeenCalledWith(['m-00001-of-00002.gguf', 'm-00002-of-00002.gguf']);
  });
});
