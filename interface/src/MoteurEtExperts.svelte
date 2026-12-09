<!--
  Le moteur partagé et les nombres d'experts à mesurer : ce que la vitesse et la qualité demandent toutes deux.
-->
<script lang="ts">
  import type { MoteurInstalle, Resume } from './api';
  import { lireValeurs, valeursProposees } from './courbe';

  interface Props {
    /** `null` tant que la liste n'est pas lue. */
    moteurs: MoteurInstalle[] | null;
    experts: Resume['experts'] | null;
    moteur: MoteurInstalle | undefined;
    /** Les nombres demandés ; vide pour un modèle dense, `null` si la saisie ne se lit pas. */
    valeurs: number[] | null;
  }

  let { moteurs, experts, moteur = $bindable(), valeurs = $bindable() }: Props = $props();

  let choix = $state(0);
  /** Ce que l'utilisateur a tapé ; vide, les valeurs proposées servent. */
  let saisie = $state('');
  const proposees = $derived(
    experts?.moe ? valeursProposees(experts.actifs.valeur, experts.totaux.valeur).join(', ') : '',
  );

  $effect(() => {
    moteur = moteurs?.[choix];
    valeurs = experts?.moe ? lireValeurs(saisie.trim() === '' ? proposees : saisie) : [];
  });
</script>

{#if moteurs !== null && moteurs.length === 0}
  <p class="erreur" role="alert">
    Aucun moteur llama.cpp dans %USERPROFILE%\.Aria\moteurs : installe-le depuis une autre appli Aria.
  </p>
{/if}
<div class="champs">
  <label>
    Moteur
    <select bind:value={choix}>
      {#each moteurs ?? [] as m, i (`${m.nom} ${m.version}`)}
        <option value={i}>{m.nom} {m.version}</option>
      {/each}
    </select>
  </label>
  {#if experts?.moe}
    <label>
      Experts actifs ({experts.actifs.valeur ?? '?'} sur {experts.totaux.valeur ?? '?'} dans le fichier)
      <input type="text" bind:value={saisie} placeholder={proposees} />
    </label>
  {:else}
    <p class="discret">Modèle dense : une seule mesure, sans réglage d'experts.</p>
  {/if}
</div>

<style>
  .champs {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(220px, 1fr));
    gap: 12px;
    margin: 12px 0;
  }
  label {
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    gap: 4px;
    color: var(--texte-2);
  }
  input,
  select {
    background: var(--fond);
    border: 1px solid var(--ligne);
    color: var(--texte);
    font: 14px var(--police);
    padding: 7px 9px;
  }
  input:focus-visible,
  select:focus-visible {
    outline: 2px solid var(--cyan);
  }
  .erreur {
    color: var(--orange);
  }
</style>
