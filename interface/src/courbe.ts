// La géométrie des courbes par nombre d'experts et la lecture des valeurs saisies : des fonctions pures, testées sans fenêtre.

/** Taille du dessin, en unités du `viewBox`, et ses marges (place des graduations). */
export const DESSIN = { largeur: 420, hauteur: 230, gauche: 46, droite: 16, haut: 14, bas: 34 } as const;

/** Un point à tracer : un nombre d'experts, la valeur mesurée et les bornes de son incertitude. */
export interface Mesuree {
  experts: number;
  valeur: number;
  bas: number;
  haut: number;
}

/** Un point placé dans le dessin, avec les extrémités de sa barre d'incertitude. */
export interface Place extends Mesuree {
  x: number;
  y: number;
  yHaut: number;
  yBas: number;
  /** Sa valeur s'écrit à côté du point : le premier, le dernier et le repère, pour ne rien chevaucher. */
  etiquette: boolean;
}

export interface Courbe {
  points: Place[];
  /** Le tracé de la ligne. */
  ligne: string;
  /** Graduations de l'axe des valeurs, de zéro au-dessus du maximum. */
  graduations: { valeur: number; y: number }[];
}

/** Un pas de graduation rond : 1, 2 ou 5 fois une puissance de dix. */
export function pasRond(etendue: number, nombre = 4): number {
  if (!(etendue > 0)) return 1;
  const brut = etendue / nombre;
  const puissance = 10 ** Math.floor(Math.log10(brut));
  const facteur = [1, 2, 5].find((f) => f * puissance >= brut) ?? 10;
  return facteur * puissance;
}

/** Place les points : experts en abscisse (à leur valeur), la mesure en ordonnée depuis zéro. */
export function courbe(mesurees: readonly Mesuree[], repere: number | null = null): Courbe {
  const { largeur, hauteur, gauche, droite, haut, bas } = DESSIN;
  const triees = [...mesurees].sort((a, b) => a.experts - b.experts);
  const maximum = Math.max(0, ...triees.map((m) => m.haut));
  const pas = pasRond(maximum);
  const sommet = Math.max(pas, Math.ceil(maximum / pas) * pas);
  const premier = triees[0]?.experts ?? 0;
  const dernier = triees.at(-1)?.experts ?? 0;
  const utile = largeur - gauche - droite - 24;
  const x = (experts: number): number =>
    dernier === premier ? gauche + 12 + utile / 2 : gauche + 12 + (utile * (experts - premier)) / (dernier - premier);
  const y = (valeur: number): number => hauteur - bas - ((hauteur - bas - haut) * valeur) / sommet;
  const points = triees.map((m, i) => ({
    ...m,
    etiquette: i === 0 || i === triees.length - 1 || m.experts === repere,
    x: x(m.experts),
    y: y(m.valeur),
    yHaut: y(m.haut),
    yBas: y(Math.max(0, m.bas)),
  }));
  const graduations = Array.from({ length: Math.round(sommet / pas) + 1 }, (_, i) => ({
    valeur: i * pas,
    y: y(i * pas),
  }));
  const ligne = points.map((p, i) => `${i === 0 ? 'M' : 'L'}${p.x.toFixed(1)} ${p.y.toFixed(1)}`).join(' ');
  return { points, ligne, graduations };
}

/** « 2, 4 8;16 » devient [2, 4, 8, 16] ; `null` si un morceau n'est pas un entier positif. */
export function lireValeurs(texte: string): number[] | null {
  const morceaux = texte.split(/[\s,;]+/).filter((m) => m !== '');
  if (!morceaux.every((m) => /^[1-9]\d{0,6}$/.test(m))) return null;
  return [...new Set(morceaux.map(Number))];
}

/** Les valeurs proposées autour de celle du fichier : le quart, la moitié, elle, une fois et demie, le double. */
export function valeursProposees(natif: number | null, totaux: number | null): number[] {
  if (natif === null || totaux === null || natif < 1) return [];
  const brutes = [natif / 4, natif / 2, natif, natif * 1.5, natif * 2].map((v) => Math.round(v));
  return [...new Set(brutes.filter((v) => v >= 1 && v <= totaux))].sort((a, b) => a - b);
}

/** Un point d'un nuage : une position et les bornes de son incertitude sur chaque axe. */
export interface Couple {
  experts: number;
  x: number;
  xBas: number;
  xHaut: number;
  y: number;
  yBas: number;
  yHaut: number;
}

export interface Nuage {
  points: (Couple & { px: number; py: number; pxBas: number; pxHaut: number; pyBas: number; pyHaut: number })[];
  /** Relie les points dans l'ordre des experts : le chemin parcouru en les faisant varier. */
  ligne: string;
  graduationsX: { valeur: number; x: number }[];
  graduationsY: { valeur: number; y: number }[];
}

/**
 * Place des couples (vitesse, justesse en %). L'ordonnée va de 0 à 100 ; l'abscisse encadre les vitesses mesurées,
 * sans partir de zéro : c'est une position, pas une grandeur comparée à rien.
 */
export function nuage(couples: readonly Couple[]): Nuage {
  const { largeur, hauteur, gauche, droite, haut, bas } = DESSIN;
  const tries = [...couples].sort((a, b) => a.experts - b.experts);
  const minimum = tries.length ? Math.min(...tries.map((c) => c.xBas)) : 0;
  const maximum = tries.length ? Math.max(...tries.map((c) => c.xHaut)) : 1;
  const pas = pasRond(maximum - minimum || maximum || 1);
  const debut = Math.max(0, Math.floor(minimum / pas) * pas - (minimum === maximum ? pas : 0));
  const fin = Math.max(debut + pas, Math.ceil(maximum / pas) * pas);
  const px = (v: number): number => gauche + 12 + ((largeur - gauche - droite - 24) * (v - debut)) / (fin - debut);
  const py = (v: number): number => hauteur - bas - ((hauteur - bas - haut) * v) / 100;
  const points = tries.map((c) => ({
    ...c,
    px: px(c.x),
    py: py(c.y),
    pxBas: px(Math.max(debut, c.xBas)),
    pxHaut: px(Math.min(fin, c.xHaut)),
    pyBas: py(c.yBas),
    pyHaut: py(c.yHaut),
  }));
  const graduationsX = Array.from({ length: Math.round((fin - debut) / pas) + 1 }, (_, i) => ({
    valeur: debut + i * pas,
    x: px(debut + i * pas),
  }));
  const graduationsY = [0, 25, 50, 75, 100].map((valeur) => ({ valeur, y: py(valeur) }));
  const ligne = points.map((p, i) => `${i === 0 ? 'M' : 'L'}${p.px.toFixed(1)} ${p.py.toFixed(1)}`).join(' ');
  return { points, ligne, graduationsX, graduationsY };
}
