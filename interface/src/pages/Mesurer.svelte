<!--
  Mesurer : la vitesse du modèle ouvert, selon le nombre d'experts actifs. Un llama-server par valeur, sur la boucle
  locale ; le modèle n'est jamais écrit.
-->
<script lang="ts">
  import { onMount } from 'svelte';
  import { ASavoir, Bouton, Panneau, TacheEnCours, taches } from 'aria-interface';
  import { entier } from '../affichage';
  import Courbe from '../Courbe.svelte';
  import { lireValeurs, type Mesuree } from '../courbe';
  import MoteurEtExperts from '../MoteurEtExperts.svelte';
  import { modele } from '../modele.svelte';
  import { vitesses } from '../vitesse.svelte';
  import type { MoteurInstalle } from '../api';

  interface Props {
    signaler: (texte: string, erreur?: boolean) => void;
  }

  let { signaler }: Props = $props();

  const resume = $derived(modele.resume);
  const experts = $derived(resume?.experts ?? null);
  const essais = $derived(Object.values(taches).filter((t) => t.libelle === 'Mesure de vitesse'));

  let moteur = $state<MoteurInstalle | undefined>(undefined);
  /** Les nombres d'experts à mesurer ; vide pour un modèle dense. */
  let valeurs = $state.raw<number[] | null>(null);
  let repetitions = $state(3);
  let generation = $state(128);
  let prompt = $state(512);
  let couches = $state<number | null>(null);
  let expertsCpu = $state<number | null>(null);

  onMount(() => void vitesses.chercherMoteurs());

  /** La série affichée est celle du modèle ouvert. */
  const serie = $derived(vitesses.modele === resume?.fichier.chemin ? vitesses.serie : null);
  const resultats = $derived(serie?.resultats ?? []);
  const repere = $derived(experts?.actifs.valeur ?? null);
  const points = (quoi: 'lecture' | 'generation') =>
    resultats.flatMap((r) => {
      const n = r.configuration.reglages.experts_actifs;
      if (n === null) return [];
      const { moyenne, ecart_type } = r[quoi];
      return [{ experts: n, valeur: moyenne, bas: moyenne - ecart_type, haut: moyenne + ecart_type }];
    });
  const avertissements = $derived([...new Set([...(serie?.avertissements ?? []), ...resultats.flatMap((r) => r.avertissements)])]);
  const chiffre = (n: number): string => n.toLocaleString('fr-FR', { maximumFractionDigits: 1, minimumFractionDigits: 1 });

  const legende = (p: Mesuree): string => ` experts :  jetons par seconde, ± `;

  async function mesurer() {
    if (!resume || !moteur) return;
    if (valeurs === null) {
      signaler("Les nombres d'experts sont des entiers séparés par des virgules.", true);
      return;
    }
    await vitesses.mesurer(
      resume.fichier.parties,
      moteur,
      {
        couchesGpu: couches,
        expertsCpu,
        contexte: Math.max(4096, prompt + generation + 16),
        prompt,
        generation,
        repetitions,
        echauffement: 1,
      },
      valeurs,
    );
  }
</script>

<h1>Mesurer</h1>
<p class="sous-titre">La vitesse d'un modèle, selon le nombre d'experts actifs.</p>

<Panneau titre="Mesure" accentue>
  {#if !resume}
    <p class="discret">Ouvre d'abord un modèle : celui de la page « Inspecter » est mesuré ici.</p>
    <div class="actions">
      <Bouton genre="principal" onclick={() => void modele.choisir()}>Ouvrir un modèle</Bouton>
    </div>
  {:else}
    <p class="code coupe">{resume.fichier.chemin}</p>
    <MoteurEtExperts moteurs={vitesses.moteurs} {experts} bind:moteur bind:valeurs />
    <div class="champs">
      <label>
        Répétitions
        <input type="number" min="1" max="100" bind:value={repetitions} />
      </label>
    </div>
    <details>
      <summary>Réglages avancés</summary>
      <div class="champs">
        <label>Jetons de prompt <input type="number" min="1" bind:value={prompt} /></label>
        <label>Jetons générés <input type="number" min="1" bind:value={generation} /></label>
        <label>Couches sur la carte (vide : le moteur choisit) <input type="number" min="0" bind:value={couches} /></label>
        <label>Couches d'experts sur le processeur <input type="number" min="0" bind:value={expertsCpu} /></label>
      </div>
    </details>
    {#each essais as tache (tache.id)}
      <TacheEnCours {tache} {signaler} />
    {/each}
    {#if vitesses.erreur}<p class="erreur" role="alert">{vitesses.erreur}</p>{/if}
    <div class="actions">
      <Bouton genre="principal" desactive={vitesses.enCours || !moteur} onclick={() => void mesurer()}>Mesurer</Bouton>
    </div>
  {/if}
</Panneau>

{#if serie && resultats.length > 0}
  <div class="suite">
    <ASavoir>
      Des vitesses seulement : la qualité des réponses n'est pas mesurée ici. Ferme les autres applis qui se servent de
      la carte graphique avant de comparer.
    </ASavoir>
  </div>
  {#if avertissements.length > 0}
    <Panneau titre="À noter">
      <ul>
        {#each avertissements as a (a)}
          <li>{a}</li>
        {/each}
      </ul>
    </Panneau>
  {/if}
  {#if points('generation').length > 1}
    <Panneau titre="Courbes">
      <div class="courbes">
        <Courbe titre="Génération, jetons par seconde" serie="generation" mesurees={points('generation')} {repere} {legende} />
        <Courbe titre="Lecture du prompt, jetons par seconde" serie="lecture" mesurees={points('lecture')} {repere} {legende} />
      </div>
    </Panneau>
  {/if}
  <Panneau titre="Valeurs">
    <table>
      <thead>
        <tr>
          <th scope="col">Experts actifs</th>
          <th scope="col" class="nombre">Génération (jetons/s)</th>
          <th scope="col" class="nombre">Lecture (jetons/s)</th>
        </tr>
      </thead>
      <tbody>
        {#each resultats as r (r.date + String(r.configuration.reglages.experts_actifs))}
          <tr>
            <th scope="row">{r.configuration.reglages.experts_actifs ?? 'modèle tel quel'}</th>
            <td class="nombre">{chiffre(r.generation.moyenne)} ± {chiffre(r.generation.ecart_type)}</td>
            <td class="nombre">{chiffre(r.lecture.moyenne)} ± {chiffre(r.lecture.ecart_type)}</td>
          </tr>
        {/each}
      </tbody>
    </table>
    {#if resultats[0]}
      <p class="discret">
        {resultats[0].configuration.moteur.nom}
        {resultats[0].configuration.moteur.version}, {resultats[0].configuration.moteur.carte_graphique ?? 'carte inconnue'} ;
        prompt de {entier(resultats[0].jetons_lus)} jetons, {entier(resultats[0].configuration.reglages.generation_jetons)} générés.
      </p>
    {/if}
    {#if serie.fichier}<p class="discret coupe">Série gardée : <span class="code">{serie.fichier}</span></p>{/if}
  </Panneau>
{/if}

<style>
  .actions {
    display: flex;
    justify-content: flex-end;
    margin-top: 16px;
  }
  .suite {
    margin-top: 18px;
  }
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
  input {
    background: var(--fond);
    border: 1px solid var(--ligne);
    color: var(--texte);
    font: 14px var(--police);
    padding: 7px 9px;
  }
  input:focus-visible,
  summary:focus-visible {
    outline: 2px solid var(--cyan);
  }
  summary {
    cursor: pointer;
    color: var(--texte-2);
  }
  .coupe {
    overflow-wrap: anywhere;
  }
  .erreur {
    color: var(--orange);
  }
  .courbes {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(320px, 1fr));
    gap: 20px;
  }
  table {
    width: 100%;
    border-collapse: collapse;
  }
  th,
  td {
    padding: 5px 10px 5px 0;
    border-bottom: 1px solid var(--ligne);
    text-align: left;
    font-weight: 400;
  }
  thead th,
  tbody th {
    color: var(--texte-2);
  }
  .nombre {
    text-align: right;
    white-space: nowrap;
  }
</style>
