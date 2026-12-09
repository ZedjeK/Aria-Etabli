import { describe, expect, it } from 'vitest';
import { DESSIN, courbe, lireValeurs, pasRond, valeursProposees } from './courbe';

describe('la courbe', () => {
  const trois = courbe([
    { experts: 8, valeur: 100, bas: 98, haut: 102 },
    { experts: 2, valeur: 130, bas: 130, haut: 130 },
    { experts: 16, valeur: 80, bas: 76, haut: 84 },
  ]);

  it('range les points par nombre d’experts, à leur vraie distance', () => {
    expect(trois.points.map((p) => p.experts)).toEqual([2, 8, 16]);
    const [a, b, c] = trois.points;
    if (!a || !b || !c) throw new Error('trois points attendus');
    expect((b.x - a.x) / (c.x - a.x)).toBeCloseTo(6 / 14);
    expect(a.y).toBeLessThan(c.y);
    expect(b.yHaut).toBeLessThan(b.yBas);
  });

  it('part de zéro et dépasse le maximum', () => {
    expect(trois.graduations[0]).toEqual({ valeur: 0, y: DESSIN.hauteur - DESSIN.bas });
    expect(trois.graduations.at(-1)?.valeur).toBeGreaterThanOrEqual(130);
    expect(trois.ligne.startsWith('M')).toBe(true);
  });

  it('n’étiquette que les extrémités et le nombre du fichier', () => {
    const mesurees = [2, 4, 8, 12, 16].map((experts) => ({ experts, valeur: 10, bas: 10, haut: 10 }));
    const etiquetes = courbe(mesurees, 8).points.filter((p) => p.etiquette);
    expect(etiquetes.map((p) => p.experts)).toEqual([2, 8, 16]);
  });

  it('supporte un seul point ou aucun', () => {
    expect(courbe([{ experts: 8, valeur: 10, bas: 10, haut: 10 }]).points).toHaveLength(1);
    expect(courbe([]).points).toHaveLength(0);
  });

  it('a des graduations rondes', () => {
    expect(pasRond(130)).toBe(50);
    expect(pasRond(900)).toBe(500);
    expect(pasRond(0)).toBe(1);
  });
});

describe('les valeurs d’experts', () => {
  it('se lisent avec virgules, espaces ou points-virgules, sans doublon', () => {
    expect(lireValeurs('2, 4 8;4')).toEqual([2, 4, 8]);
    expect(lireValeurs('')).toEqual([]);
  });

  it('sont refusées si ce ne sont pas des entiers positifs', () => {
    expect(lireValeurs('2, huit')).toBeNull();
    expect(lireValeurs('0')).toBeNull();
    expect(lireValeurs('-4')).toBeNull();
    expect(lireValeurs('1.5')).toBeNull();
  });

  it('proposées encadrent celle du fichier sans dépasser le total', () => {
    expect(valeursProposees(8, 128)).toEqual([2, 4, 8, 12, 16]);
    expect(valeursProposees(8, 10)).toEqual([2, 4, 8]);
    expect(valeursProposees(null, 128)).toEqual([]);
  });
});
