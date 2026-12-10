<!--
  Qualité : le modèle ouvert répond aux mêmes problèmes de calcul (GSM8K), pour chaque nombre d'experts actifs. Le jeu
  ne se télécharge que sur un clic.
-->
<script lang="ts">
  import { onMount } from 'svelte';
  import { ASavoir, Bouton, Panneau, TacheEnCours, octetsLisibles, taches } from 'aria-interface';
  import type { Mode, MoteurInstalle } from '../api';
  import Courbe from '../Courbe.svelte';
  import type { Mesuree } from '../courbe';
  import { evaluation } from '../evaluation.svelte';
  import { modele } from '../modele.svelte';
  import MoteurEtExperts from '../MoteurEtExperts.svelte';
  import { vitesses } from '../vitesse.svelte';

  interface Props {
    signaler: (texte: string, erreur?: boolean) => void;
  }

  let { signaler }: Props = $props();

  const resume = $derived(modele.resume);
  const experts = $derived(resume?.experts ?? null);
  const essais = $derived(
    Object.values(taches).filter(
      (t) => t.libelle === 'Évaluation de la qualité' || t.libelle === 'Téléchargement de GSM8K',
    ),
  );

  let moteur = $state<MoteurInstalle | undefined>(undefined);
  let valeurs = $state.raw<number[] | null>(null);
  let questions = $state(50);
  /** Choisie par l'utilisateur ; sinon, la conversation quand le modèle a un gabarit. */
  let choisie = $state<Mode | null>(null);
  const gabarit = $derived(resume?.tokenizer.template_de_chat.present ?? false);
  const mode = $derived<Mode>(gabarit ? (choisie ?? 'chat') : 'brut');

  onMount(() => {
    void vitesses.chercherMoteurs();
    void evaluation.lireJeu();
  });

  /** La série affichée est celle du modèle ouvert. */
  const serie = $derived(evaluation.modele === resume?.fichier.chemin ? evaluation.serie : null);
  const resultats = $derived(serie?.resultats ?? []);
  const repere = $derived(experts?.actifs.valeur ?? null);
  const points = $derived(
    resultats.flatMap((r) => {
      const n = r.configuration.reglages.experts_actifs;
      if (n === null) return [];
      const { proportion, wilson_bas, wilson_haut } = r.strict;
      return [{ experts: n, valeur: proportion * 100, bas: wilson_bas * 100, haut: wilson_haut * 100 }];
    }),
  );

  const pourcent = (v: number): string => v.toLocaleString('fr-FR', { maximumFractionDigits: 0 });
  const legende = (p: Mesuree): string =>
    `${p.experts} experts : ${pourcent(p.valeur)} % de réponses justes, entre ${pourcent(p.bas)} et ${pourcent(p.haut)} %`;

  async function evaluer() {
    if (!resume || !moteur) return;
    if (valeurs === null) {
      signaler("Les nombres d'experts sont des entiers séparés par des virgules.", true);
      return;
    }
    await evaluation.evaluer(resume.fichier.parties, moteur, valeurs, questions, mode);
  }
</script>

<h1>Qualité</h1>
<p class="sous-titre">La part de réponses justes, selon le nombre d'experts actifs.</p>

{#if evaluation.jeu && !evaluation.pret}
  <Panneau titre="Jeu de test" accentue>
    <p>
      GSM8K, des problèmes de calcul de niveau primaire (OpenAI, licence MIT). Deux fichiers, depuis
      raw.githubusercontent.com (dépôt openai/grade-school-math, version figée), vérifiés par leur empreinte :
    </p>
    <ul>
      {#each evaluation.jeu.fichiers as f (f.nom)}
        <li><span class="code">{f.nom}</span>, {octetsLisibles(f.taille)}{f.present ? ' : déjà là' : ''}</li>
      {/each}
    </ul>
    <p class="discret coupe">Rangés dans {evaluation.jeu.dossier}. Rien n'est envoyé.</p>
    {#each essais as tache (tache.id)}
      <TacheEnCours {tache} {signaler} />
    {/each}
    {#if evaluation.erreur}<p class="erreur" role="alert">{evaluation.erreur}</p>{/if}
    <div class="actions">
      <Bouton genre="principal" desactive={evaluation.telechargement} onclick={() => void evaluation.telecharger()}>
        Télécharger le jeu
      </Bouton>
    </div>
  </Panneau>
{:else}
  <Panneau titre="Évaluation" accentue>
    {#if !resume}
      <p class="discret">Ouvre d'abord un modèle : celui de la page « Inspecter » est évalué ici.</p>
      <div class="actions">
        <Bouton genre="principal" onclick={() => void modele.choisir()}>Ouvrir un modèle</Bouton>
      </div>
    {:else}
      <p class="code coupe">{resume.fichier.chemin}</p>
      <MoteurEtExperts moteurs={vitesses.moteurs} {experts} bind:moteur bind:valeurs />
      <div class="champs">
        <label>
          Questions (1 à 1319)
          <input type="number" min="1" max="1319" bind:value={questions} />
        </label>
        <label>
          Façon de questionner
          <select value={mode} onchange={(e) => (choisie = e.currentTarget.value === 'brut' ? 'brut' : 'chat')}>
            {#if gabarit}<option value="chat">Conversation, avec le gabarit du modèle</option>{/if}
            <option value="brut">Complétion brute, comme lm-evaluation-harness</option>
          </select>
        </label>
      </div>
      <p class="discret">
        Les mêmes questions pour chaque valeur. Compte une à quelques secondes par question et par valeur ; plus il y en
        a, plus l'intervalle se resserre.
      </p>
      {#each essais as tache (tache.id)}
        <TacheEnCours {tache} {signaler} />
      {/each}
      {#if evaluation.erreur}<p class="erreur" role="alert">{evaluation.erreur}</p>{/if}
      <div class="actions">
        <Bouton genre="principal" desactive={evaluation.enCours || !moteur} onclick={() => void evaluer()}>
          Évaluer
        </Bouton>
      </div>
    {/if}
  </Panneau>
{/if}

{#if serie && resultats.length > 0}
  <div class="suite">
    <ASavoir>
      L'intervalle à 95 % dit l'incertitude : deux valeurs dont les intervalles se recouvrent ne se départagent pas. Ces
      scores ne se comparent pas aux scores publiés.
    </ASavoir>
  </div>
  {#if points.length > 1}
    <Panneau titre="Courbe">
      <div class="courbe">
        <Courbe titre="Réponses justes, %" serie="qualite" mesurees={points} {repere} {legende} />
      </div>
    </Panneau>
  {/if}
  <Panneau titre="Scores">
    <table>
      <thead>
        <tr>
          <th scope="col">Experts actifs</th>
          <th scope="col" class="nombre">Réponses justes</th>
          <th scope="col" class="nombre">Intervalle à 95 %</th>
          <th scope="col" class="nombre">Dernier nombre juste</th>
        </tr>
      </thead>
      <tbody>
        {#each resultats as r (r.date + String(r.configuration.reglages.experts_actifs))}
          <tr>
            <th scope="row">{r.configuration.reglages.experts_actifs ?? 'modèle tel quel'}</th>
            <td class="nombre">{r.strict.bonnes} / {r.strict.total}, soit {pourcent(r.strict.proportion * 100)} %</td>
            <td class="nombre">{pourcent(r.strict.wilson_bas * 100)} à {pourcent(r.strict.wilson_haut * 100)} %</td>
            <td class="nombre">{r.flexible.bonnes} / {r.flexible.total}</td>
          </tr>
        {/each}
      </tbody>
    </table>
    <p class="discret">
      « Réponses justes » lit le nombre après « #### » (filtre strict-match) ; « Dernier nombre juste » prend le dernier
      nombre écrit (flexible-extract). Questions posées
      {resultats[0]?.configuration.protocole.mode === 'brut' ? 'en complétion brute' : 'en conversation'}.
    </p>
    {#if serie.fichier}<p class="discret coupe">Réponses gardées : <span class="code">{serie.fichier}</span></p>{/if}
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
  label {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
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
  .coupe {
    overflow-wrap: anywhere;
  }
  .erreur {
    color: var(--orange);
  }
  .courbe {
    max-width: 460px;
  }
  .champs {
    display: flex;
    flex-wrap: wrap;
    gap: 12px;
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
