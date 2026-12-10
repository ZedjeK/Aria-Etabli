<!--
  Qualité contre vitesse : un point par nombre d'experts, avec ses deux incertitudes, relié au suivant. Le tableau de
  la page donne les mêmes valeurs en texte.
-->
<script lang="ts">
  import { DESSIN, nuage, type Couple } from './courbe';

  interface Props {
    couples: Couple[];
    /** Ce que dit un point au survol. */
    legende: (c: Couple) => string;
  }

  let { couples, legende }: Props = $props();

  const dessin = $derived(nuage(couples));
  const chiffre = (n: number): string => n.toLocaleString('fr-FR', { maximumFractionDigits: 0 });
  const { largeur, hauteur, gauche, droite, haut, bas } = DESSIN;
</script>

<figure>
  <figcaption>Réponses justes (%) selon la vitesse de génération ; le nombre à côté d'un point est celui des experts</figcaption>
  <svg viewBox="0 0 {largeur} {hauteur}" role="img" aria-label="Qualité contre vitesse, un point par nombre d'experts">
    {#each dessin.graduationsY as g (g.valeur)}
      <line class="grille" x1={gauche} x2={largeur - droite} y1={g.y} y2={g.y} />
      <text class="axe fin" x={gauche - 8} y={g.y + 4}>{g.valeur}</text>
    {/each}
    {#each dessin.graduationsX as g (g.valeur)}
      <text class="axe milieu" x={g.x} y={hauteur - bas + 16}>{chiffre(g.valeur)}</text>
    {/each}
    <text class="axe milieu" x={(gauche + largeur - droite) / 2} y={hauteur - 4}>jetons par seconde</text>
    <line class="grille" x1={gauche} x2={gauche} y1={haut} y2={hauteur - bas} />
    <path class="ligne" d={dessin.ligne} />
    {#each dessin.points as p (p.experts)}
      <g class="point">
        <title>{legende(p)}</title>
        <line class="ecart" x1={p.px} x2={p.px} y1={p.pyHaut} y2={p.pyBas} />
        <line class="ecart" x1={p.pxBas} x2={p.pxHaut} y1={p.py} y2={p.py} />
        <circle class="marque" cx={p.px} cy={p.py} r="4.5" />
        <circle class="cible" cx={p.px} cy={p.py} r="14" />
        <text class="valeur" x={p.px + 7} y={p.pyEtiquette}>{p.experts}</text>
      </g>
    {/each}
  </svg>
</figure>

<style>
  figure {
    margin: 0;
    max-width: 640px;
  }
  figcaption {
    color: var(--texte-2);
    margin-bottom: 6px;
  }
  svg {
    display: block;
    width: 100%;
    height: auto;
  }
  .grille {
    stroke: var(--ligne);
    stroke-width: 1;
  }
  .axe,
  .valeur {
    fill: var(--texte-2);
    font: 11px var(--police-code);
  }
  .fin {
    text-anchor: end;
  }
  .milieu {
    text-anchor: middle;
  }
  .valeur {
    fill: var(--texte);
  }
  .ligne {
    fill: none;
    stroke: #1fa9b8;
    stroke-width: 2;
    opacity: 0.5;
  }
  .ecart {
    stroke: #1fa9b8;
    stroke-width: 2;
    opacity: 0.55;
  }
  .marque {
    fill: #1fa9b8;
    stroke: var(--panneau);
    stroke-width: 2;
  }
  .cible {
    fill: transparent;
  }
  .point:hover .marque {
    stroke: var(--texte);
  }
</style>
