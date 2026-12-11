<!--
  Ressortir le modèle : une copie du GGUF avec le réglage qu'une courbe justifie. Seul le nombre d'experts actifs
  change ; les poids et le modèle d'origine ne sont pas touchés. Rien n'est écrit avant le clic.
-->
<script lang="ts">
  import { onMount } from 'svelte';
  import { ASavoir, Bouton, Panneau, TacheEnCours, taches } from 'aria-interface';
  import type { Compromis } from './api';
  import { MARGE_MAX, Ressortir, go, margeValide, placeSuffisante } from './ressortir.svelte';

  interface Props {
    courbe: Compromis;
    /** Les fichiers du modèle ouvert, la première partie d'abord. */
    chemins: readonly string[];
    /** Le nombre d'experts actifs du fichier d'origine. */
    natif: number;
    signaler: (texte: string, erreur?: boolean) => void;
  }

  let { courbe, chemins, natif, signaler }: Props = $props();

  const r = new Ressortir();
  const essais = $derived(Object.values(taches).filter((t) => t.libelle === 'Copie du modèle'));
  /** Les points qui changent le modèle : un nombre d'experts plus petit que celui du fichier. */
  const candidats = $derived(courbe.points.map((p) => p.experts).filter((n) => n < natif));
  const place = $derived(r.apercu ? placeSuffisante(r.apercu) : null);

  onMount(() => void r.proposer(courbe.date, natif, chemins));

  function retenir(texte: string) {
    const n = Number.parseInt(texte, 10);
    void r.retenir(Number.isNaN(n) ? null : n, chemins);
  }
</script>

<Panneau titre="Ressortir le modèle">
  <p class="discret">
    Une copie du modèle avec le réglage retenu : seul le nombre d'experts actifs change, les poids restent identiques.
    L'original n'est jamais modifié.
  </p>
  <label>
    Baisse de justesse admise, en points
    <input
      type="number"
      min="0"
      max={MARGE_MAX}
      step="1"
      bind:value={r.marge}
      onchange={() => void r.proposer(courbe.date, natif, chemins)}
    />
  </label>
  {#if r.choix}
    <p>{r.choix.raison}</p>
  {:else if !margeValide(r.marge)}
    <p class="doute">La marge est un nombre de points entre 0 et {MARGE_MAX}.</p>
  {/if}
  <label>
    Réglage de la copie
    <select value={r.experts === null ? '' : String(r.experts)} onchange={(e) => retenir(e.currentTarget.value)}>
      <option value="">{candidats.length > 0 ? 'Choisis un nombre d’experts' : 'Aucun point à retenir'}</option>
      {#each candidats as n (n)}
        <option value={String(n)}>{n} experts{n === r.choix?.experts ? ' (proposé)' : ''}</option>
      {/each}
    </select>
  </label>
  <div class="dossier">
    <Bouton desactive={r.enCours} onclick={() => void r.choisirLeDossier(chemins)}>Choisir le dossier</Bouton>
    {#if r.dossier}<span class="code coupe">{r.dossier}</span>{/if}
  </div>

  {#if r.apercu}
    <ASavoir>
      La copie prend {go(r.apercu.octets)} : {r.apercu.fichiers.join(', ')}.
      {#if r.apercu.place_libre !== null}
        Il reste {go(r.apercu.place_libre)} sur ce disque, il en faut {go(r.apercu.besoin)} avec la marge de Windows.
      {/if}
    </ASavoir>
    {#if place === false}
      <p class="erreur" role="alert">Pas assez de place sur ce disque : choisis un autre dossier.</p>
    {/if}
  {/if}
  {#each essais as tache (tache.id)}
    <TacheEnCours {tache} {signaler} />
  {/each}
  {#if r.erreur}<p class="erreur" role="alert">{r.erreur}</p>{/if}
  {#if r.ecrite}
    <p role="status">
      Copie écrite : {r.ecrite.fichiers.length} fichier{r.ecrite.fichiers.length > 1 ? 's' : ''}, {go(r.ecrite.octets)}.
      Ouvre-la dans « Inspecter » pour la mesurer comme n'importe quel modèle.
    </p>
    <p class="code coupe">{r.ecrite.fichiers[0]}</p>
  {:else if r.annulee}
    <p class="discret" role="status">Copie annulée : rien n'est resté dans le dossier.</p>
  {/if}
  <div class="actions">
    <Bouton genre="principal" desactive={!r.prete} onclick={() => void r.ecrire(chemins, courbe.date)}>
      Ressortir le modèle
    </Bouton>
  </div>
</Panneau>

<style>
  .actions {
    display: flex;
    justify-content: flex-end;
    margin-top: 16px;
  }
  .dossier {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 12px;
    margin-bottom: 12px;
  }
  label {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 4px;
    color: var(--texte-2);
    margin-bottom: 8px;
  }
  input,
  select {
    background: var(--fond);
    border: 1px solid var(--ligne);
    color: var(--texte);
    font: 14px var(--police);
    padding: 7px 9px;
    max-width: 100%;
  }
  input:focus-visible,
  select:focus-visible {
    outline: 2px solid var(--cyan);
  }
  .coupe {
    overflow-wrap: anywhere;
  }
  .erreur,
  .doute {
    color: var(--orange);
  }
</style>
