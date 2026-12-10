import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { Compromis } from './api';

const faux = vi.hoisted(() => ({
  mesurer: vi.fn(),
  evaluer: vi.fn(),
  lister: vi.fn(),
  vitesses: { enCours: false, erreur: null as string | null, serie: null as { annulee: boolean } | null },
}));

vi.mock('./api', () => ({ listerCourbes: faux.lister }));
vi.mock('aria-interface', () => ({ messageErreur: (e: unknown): string => String(e) }));
vi.mock('./vitesse.svelte', () => ({ vitesses: Object.assign(faux.vitesses, { mesurer: faux.mesurer }) }));
vi.mock('./evaluation.svelte', () => ({ evaluation: { enCours: false, erreur: null, evaluer: faux.evaluer } }));

import { courbes, memeModele, recetteDe } from './compromis.svelte';

const gardee: Compromis = {
  date: '2026-01-02',
  date_vitesse: '2026-01-01',
  modele: { fichier: 'm.gguf', taille_octets: 10, parametres: 5 },
  moteur: { nom: 'llama-cpp', version: '1.0.0', build_info: null, carte_graphique: null },
  points: [],
  valeurs: [8, 4],
  vitesse: { repetitions: 5, prompt: 256, generation: 64, couches_gpu: null, experts_cpu: 2 },
  qualite: { questions: 50, mode: 'brut' },
};
const moteur = { nom: 'llama-cpp', version: '1.0.0' };

describe('rejouer une courbe', () => {
  beforeEach(() => {
    faux.mesurer.mockReset();
    faux.evaluer.mockReset();
    faux.lister.mockReset().mockResolvedValue([gardee]);
    faux.vitesses.erreur = null;
    faux.vitesses.serie = { annulee: false };
  });

  it('reprend la recette gardée, pour la vitesse puis la qualité', async () => {
    await courbes.tracer(['C:\\x\\m.gguf'], moteur, recetteDe(gardee));
    expect(faux.mesurer).toHaveBeenCalledWith(
      ['C:\\x\\m.gguf'],
      moteur,
      expect.objectContaining({ repetitions: 5, prompt: 256, generation: 64, expertsCpu: 2, contexte: 4096 }),
      [8, 4],
    );
    expect(faux.evaluer).toHaveBeenCalledWith(['C:\\x\\m.gguf'], moteur, [8, 4], 50, 'brut');
    expect(courbes.liste).toHaveLength(1);
  });

  it('ne mesure pas la qualité si la vitesse est annulée', async () => {
    faux.vitesses.serie = { annulee: true };
    await courbes.tracer(['m.gguf'], moteur, recetteDe(gardee));
    expect(faux.evaluer).not.toHaveBeenCalled();
    expect(courbes.erreur).toContain('annulée');
    expect(courbes.enCours).toBe(false);
  });

  it('ne reconnaît que le même fichier, par son nom et sa taille', () => {
    expect(memeModele('C:\\modeles\\m.gguf', 10, gardee)).toBe(true);
    expect(memeModele('/autre/m.gguf', 10, gardee)).toBe(true);
    expect(memeModele('m.gguf', 11, gardee)).toBe(false);
    expect(memeModele('n.gguf', 10, gardee)).toBe(false);
  });
});
