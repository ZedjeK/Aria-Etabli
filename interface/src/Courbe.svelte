<!--
  Une courbe selon le nombre d'experts actifs : une seule série, son titre la nomme, avec l'incertitude de chaque
  point. Le tableau de la page donne les mêmes valeurs en texte.
-->
<script lang="ts">
  import { DESSIN, courbe, type Mesuree } from './courbe';

  interface Props {
    titre: string;
    serie: 'lecture' | 'generation' | 'qualite';
    mesurees: Mesuree[];
    /** Le nombre d'experts du fichier, étiqueté comme les extrémités. */
    repere: number | null;
    /** Ce que dit un point au survol. */
    legende: (p: Mesuree) => string;
  }

  let { titre, serie, mesurees, repere, legende }: Props = $props();

  const dessin = $derived(courbe(mesurees, repere));
  const chiffre = (n: number): string => n.toLocaleString('fr-FR', { maximumFractionDigits: 1 });
  const { largeur, hauteur, gauche, droite, bas } = DESSIN;
</script>

<figure class={serie}>
  <figcaption>{titre}</figcaption>
  <svg viewBox="0 0 {largeur} {hauteur}" role="img" aria-label="{titre}, selon le nombre d'experts actifs">
    {#each dessin.graduations as g (g.valeur)}
      <line class="grille" x1={gauche} x2={largeur - droite} y1={g.y} y2={g.y} />
      <text class="axe fin" x={gauche - 8} y={g.y + 4}>{chiffre(g.valeur)}</text>
    {/each}
    <path class="ligne" d={dessin.ligne} />
    {#each dessin.points as p (p.experts)}
      <g class="point">
        <title>{legende(p)}</title>
        <line class="ecart" x1={p.x} x2={p.x} y1={p.yHaut} y2={p.yBas} />
        <circle class="marque" cx={p.x} cy={p.y} r="4.5" />
        <circle class="cible" cx={p.x} cy={p.y} r="14" />
        {#if p.etiquette}<text class="valeur" x={p.x} y={p.yEtiquette}>{chiffre(p.valeur)}</text>{/if}
      </g>
      <text class="axe milieu" x={p.x} y={hauteur - bas + 16}>{p.experts}</text>
    {/each}
    <text class="axe milieu" x={(gauche + largeur - droite) / 2} y={hauteur - 4}>experts actifs</text>
  </svg>
</figure>

<style>
  figure {
    margin: 0;
    min-width: 0;
  }
  .lecture {
    --serie: var(--bleu);
  }
  .generation,
  .qualite {
    --serie: #1fa9b8;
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
  .milieu,
  .valeur {
    text-anchor: middle;
  }
  .valeur {
    fill: var(--texte);
  }
  .ligne {
    fill: none;
    stroke: var(--serie);
    stroke-width: 2;
  }
  .ecart {
    stroke: var(--serie);
    stroke-width: 2;
    opacity: 0.55;
  }
  .marque {
    fill: var(--serie);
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
