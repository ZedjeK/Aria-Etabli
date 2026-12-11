import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { ApercuCopie, Choix } from './api';

const faux = vi.hoisted(() => ({
  proposer: vi.fn(),
  apercu: vi.fn(),
  ressortir: vi.fn(),
  dossier: vi.fn(),
}));

vi.mock('./api', () => ({
  proposerReglage: faux.proposer,
  apercuCopie: faux.apercu,
  ressortirModele: faux.ressortir,
}));
vi.mock('aria-interface', () => ({
  choisirDossier: faux.dossier,
  messageErreur: (e: unknown): string => (e instanceof Error ? e.message : String(e)),
}));

import { MARGE_DEFAUT, Ressortir, go, margeValide, placeSuffisante } from './ressortir.svelte';

const choix = (experts: number, natif = 8): Choix => ({
  experts,
  natif,
  vitesse: 100,
  vitesse_natif: 70,
  justesse: 88,
  justesse_natif: 90,
  marge: 5,
  ecartes: [],
  raison: `${experts} experts au lieu de ${natif}.`,
});

const apercu = (libre: number | null = 100e9): ApercuCopie => ({
  cle: 'zzz.expert_used_count',
  natif: 8,
  experts: 4,
  fichiers: ['m-experts-4.gguf', 'm-experts-4.etabli.json'],
  octets: 27e9,
  besoin: 27.3e9,
  place_libre: libre,
});

const chemins = ['C:\\modeles\\m.gguf'];

beforeEach(() => {
  faux.proposer.mockReset();
  faux.apercu.mockReset();
  faux.ressortir.mockReset();
  faux.dossier.mockReset();
});

describe('les petites fonctions', () => {
  it('écrit les tailles en Go avec la virgule', () => {
    expect(go(27_000_000_000)).toBe('27,0 Go');
    expect(go(1_550_000_000)).toBe('1,6 Go');
  });

  it('accepte une marge de 0 à 50 points et rien d’autre', () => {
    for (const bonne of [0, 5, 50]) expect(margeValide(bonne)).toBe(true);
    for (const mauvaise of [-1, 51, Number.NaN, Number.POSITIVE_INFINITY, undefined, null, '5'])
      expect(margeValide(mauvaise)).toBe(false);
  });

  it('compare la place du disque au besoin, ou ne tranche pas', () => {
    expect(placeSuffisante(apercu(100e9))).toBe(true);
    expect(placeSuffisante(apercu(10e9))).toBe(false);
    expect(placeSuffisante(apercu(null))).toBeNull();
  });
});

describe('proposer', () => {
  it('retient le réglage proposé et prépare l’aperçu quand le dossier est déjà choisi', async () => {
    faux.proposer.mockResolvedValue(choix(4));
    const r = new Ressortir();
    r.dossier = 'D:\\copies';
    faux.apercu.mockResolvedValue(apercu());
    await r.proposer('2026-01-02', 8, chemins);
    expect(faux.proposer).toHaveBeenCalledWith('2026-01-02', 8, MARGE_DEFAUT);
    expect(r.experts).toBe(4);
    expect(faux.apercu).toHaveBeenCalledWith(chemins, 'D:\\copies', 4);
    expect(r.apercu?.octets).toBe(27e9);
  });

  it('ne retient rien quand le meilleur réglage est celui du fichier', async () => {
    faux.proposer.mockResolvedValue(choix(8));
    const r = new Ressortir();
    await r.proposer('d', 8, chemins);
    expect(r.experts).toBeNull();
    expect(r.prete).toBe(false);
    expect(r.choix?.experts).toBe(8);
  });

  it('refuse une marge hors limites sans interroger Rust', async () => {
    const r = new Ressortir();
    r.marge = 80;
    await r.proposer('d', 8, chemins);
    expect(faux.proposer).not.toHaveBeenCalled();
    expect(r.erreur).toContain('entre 0 et 50');
    expect(r.choix).toBeNull();
  });

  it('montre le refus de Rust tel quel', async () => {
    faux.proposer.mockRejectedValue(new Error('La courbe n’a pas de point à 8 experts.'));
    const r = new Ressortir();
    await r.proposer('d', 8, chemins);
    expect(r.erreur).toBe('La courbe n’a pas de point à 8 experts.');
    expect(r.experts).toBeNull();
  });

  it('laisse la dernière demande l’emporter sur une réponse plus lente', async () => {
    let lente: (c: Choix) => void = () => undefined;
    faux.proposer
      .mockReturnValueOnce(new Promise<Choix>((resolve) => (lente = resolve)))
      .mockResolvedValueOnce(choix(2));
    const r = new Ressortir();
    const premiere = r.proposer('d', 8, chemins);
    await r.proposer('d', 8, chemins);
    lente(choix(6));
    await premiere;
    expect(r.experts).toBe(2);
  });
});

describe('le dossier et l’aperçu', () => {
  it('ne change rien quand l’utilisateur annule la fenêtre', async () => {
    faux.dossier.mockResolvedValue(null);
    const r = new Ressortir();
    await r.choisirLeDossier(chemins);
    expect(r.dossier).toBeNull();
    expect(faux.apercu).not.toHaveBeenCalled();
  });

  it('attend un réglage avant de demander l’aperçu', async () => {
    faux.dossier.mockResolvedValue('D:\\copies');
    const r = new Ressortir();
    await r.choisirLeDossier(chemins);
    expect(r.dossier).toBe('D:\\copies');
    expect(faux.apercu).not.toHaveBeenCalled();
    faux.apercu.mockResolvedValue(apercu());
    await r.retenir(4, chemins);
    expect(r.apercu).not.toBeNull();
    expect(r.prete).toBe(true);
  });

  it('dit pourquoi l’aperçu est refusé, et ne laisse rien partir', async () => {
    faux.dossier.mockResolvedValue('D:\\copies');
    faux.apercu.mockRejectedValue(new Error('m-experts-4.gguf existe déjà dans ce dossier.'));
    const r = new Ressortir();
    await r.retenir(4, chemins);
    await r.choisirLeDossier(chemins);
    expect(r.erreur).toContain('existe déjà');
    expect(r.apercu).toBeNull();
    expect(r.prete).toBe(false);
  });

  it('refuse de partir quand le disque n’a pas la place', async () => {
    faux.dossier.mockResolvedValue('D:\\copies');
    faux.apercu.mockResolvedValue(apercu(1e9));
    const r = new Ressortir();
    await r.retenir(4, chemins);
    await r.choisirLeDossier(chemins);
    expect(r.prete).toBe(false);
  });
});

describe('ecrire', () => {
  async function prete(): Promise<Ressortir> {
    faux.dossier.mockResolvedValue('D:\\copies');
    faux.apercu.mockResolvedValue(apercu());
    const r = new Ressortir();
    await r.retenir(4, chemins);
    await r.choisirLeDossier(chemins);
    return r;
  }

  it('envoie le modèle, le dossier, le réglage, la courbe et la marge', async () => {
    const r = await prete();
    faux.ressortir.mockResolvedValue({ fichiers: ['D:\\copies\\m-experts-4.gguf'], fiche: 'f', octets: 27e9 });
    await r.ecrire(chemins, '2026-01-02');
    expect(faux.ressortir).toHaveBeenCalledWith(chemins, 'D:\\copies', 4, '2026-01-02', MARGE_DEFAUT);
    expect(r.ecrite?.fichiers).toHaveLength(1);
    expect(r.enCours).toBe(false);
    // Une fois écrite, la même copie ne repart pas deux fois.
    expect(r.prete).toBe(false);
  });

  it('dit qu’une copie annulée n’a rien laissé', async () => {
    const r = await prete();
    faux.ressortir.mockResolvedValue(null);
    await r.ecrire(chemins, 'd');
    expect(r.annulee).toBe(true);
    expect(r.ecrite).toBeNull();
    expect(r.prete).toBe(true);
  });

  it('montre l’échec et reste utilisable', async () => {
    const r = await prete();
    faux.ressortir.mockRejectedValue(new Error('Le disque est peut-être plein.'));
    await r.ecrire(chemins, 'd');
    expect(r.erreur).toBe('Le disque est peut-être plein.');
    expect(r.enCours).toBe(false);
    expect(r.ecrite).toBeNull();
  });

  it('ne fait rien sans aperçu valable', async () => {
    const r = new Ressortir();
    await r.ecrire(chemins, 'd');
    expect(faux.ressortir).not.toHaveBeenCalled();
  });
});
