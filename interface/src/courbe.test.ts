import { describe, expect, it } from 'vitest';
import { DESSIN, courbe, legendeVitesse, lireValeurs, nuage, pasRond, valeursProposees } from './courbe';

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

describe('le nuage qualité contre vitesse', () => {
  const couple = (experts: number, x: number, y: number) => ({
    experts,
    x,
    xBas: x - 1,
    xHaut: x + 1,
    y,
    yBas: y - 10,
    yHaut: Math.min(100, y + 10),
  });

  it('place plus vite à droite et plus juste en haut, reliés par nombre d’experts', () => {
    const n = nuage([couple(8, 119, 90), couple(4, 127, 85)]);
    const [quatre, huit] = n.points;
    if (!quatre || !huit) throw new Error('deux points attendus');
    expect(quatre.experts).toBe(4);
    expect(quatre.px).toBeGreaterThan(huit.px);
    expect(huit.py).toBeLessThan(quatre.py);
    expect(n.ligne.startsWith('M')).toBe(true);
  });

  it('encadre les vitesses sans partir de zéro', () => {
    const n = nuage([couple(4, 127, 85), couple(8, 119, 90)]);
    expect(n.graduationsX[0]?.valeur).toBeGreaterThan(0);
    expect(n.graduationsX.at(-1)?.valeur).toBeGreaterThanOrEqual(128);
    expect(n.graduationsY.map((g) => g.valeur)).toEqual([0, 25, 50, 75, 100]);
  });

  it('garde entière l’étiquette d’un point à 100 %', () => {
    const [haut, milieu] = nuage([couple(4, 80, 100), couple(8, 90, 50)]).points;
    if (!haut || !milieu) throw new Error('deux points attendus');
    expect(haut.pyEtiquette).toBeGreaterThanOrEqual(10);
    expect(milieu.pyEtiquette).toBe(milieu.py - 8);
  });

  it('supporte un seul point ou aucun', () => {
    expect(nuage([couple(8, 100, 50)]).points[0]?.px).toBeGreaterThan(DESSIN.gauche);
    expect(nuage([]).points).toHaveLength(0);
  });
});

describe('les courbes de vitesse', () => {
  const mesuree = { experts: 8, valeur: 55.3, bas: 52.5, haut: 58.1 };

  it('disent au survol les experts, la vitesse et son écart', () => {
    expect(legendeVitesse(mesuree)).toBe('8 experts : 55,3 jetons par seconde, ± 2,8');
    expect(legendeVitesse({ ...mesuree, experts: 1 })).toMatch(/^1 expert :/);
  });

  it('gardent entière l’étiquette d’un point au sommet', () => {
    const [point] = courbe([{ experts: 8, valeur: 100, bas: 100, haut: 100 }]).points;
    expect(point?.yEtiquette).toBeGreaterThanOrEqual(10);
  });
});
