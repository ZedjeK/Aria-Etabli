<!--
  Courbe : qualité contre vitesse, selon le nombre d'experts actifs. Tracer mesure les deux ; une courbe gardée se
  rejoue avec sa recette.
-->
<script lang="ts">
  import { onMount } from 'svelte';
  import { ASavoir, Bouton, Panneau, TacheEnCours, taches } from 'aria-interface';
  import type { Mode, MoteurInstalle } from '../api';
  import { courbes, memeModele, recetteDe } from '../compromis.svelte';
  import type { Couple } from '../courbe';
  import { evaluation } from '../evaluation.svelte';
  import { modele } from '../modele.svelte';
  import MoteurEtExperts from '../MoteurEtExperts.svelte';
  import Nuage from '../Nuage.svelte';
  import Copie from '../Copie.svelte';
  import { vitesses } from '../vitesse.svelte';

  interface Props {
    signaler: (texte: string, erreur?: boolean) => void;
  }

  let { signaler }: Props = $props();

  const resume = $derived(modele.resume);
  const experts = $derived(resume?.experts ?? null);
  /** Le nombre d'experts actifs que le fichier annonce : le réglage d'origine d'une copie. */
  const natif = $derived(experts?.actifs.valeur ?? null);
  const essais = $derived(
    Object.values(taches).filter((t) => t.libelle === 'Mesure de vitesse' || t.libelle === 'Évaluation de la qualité'),
  );
  const occupe = $derived(courbes.enCours || vitesses.enCours || evaluation.enCours);

  let moteur = $state<MoteurInstalle | undefined>(undefined);
  let valeurs = $state.raw<number[] | null>(null);
  let questions = $state(50);
  let choisie = $state<Mode | null>(null);
  const gabarit = $derived(resume?.tokenizer.template_de_chat.present ?? false);
  const mode = $derived<Mode>(gabarit ? (choisie ?? 'chat') : 'brut');

  let rang = $state(0);
  const courbe = $derived(courbes.liste[rang] ?? courbes.liste[0]);
  const couples = $derived<Couple[]>(
    (courbe?.points ?? []).map((p) => ({
      experts: p.experts,
      x: p.vitesse,
      xBas: p.vitesse_bas,
      xHaut: p.vitesse_haut,
      y: p.justesse,
      yBas: p.justesse_bas,
      yHaut: p.justesse_haut,
    })),
  );
  /** Les nombres d'experts dont la vitesse n'est pas fiable. */
  const instables = $derived((courbe?.points ?? []).filter((p) => p.vitesse_etendue !== null).map((p) => p.experts));
  /** Pourquoi la courbe affichée ne peut pas être rejouée, ou rien. */
  const empechement = $derived.by(() => {
    if (!courbe) return null;
    if (!resume || !memeModele(resume.fichier.chemin, resume.fichier.taille_octets, courbe)) {
      const decoupe = /-\d{5}-of-\d{5}\.gguf$/.test(courbe.modele.fichier);
      const parties = decoupe ? ', avec les mêmes parties qu’à la mesure' : '';
      return `Pour la rejouer, ouvre ${courbe.modele.fichier} dans « Inspecter »${parties}.`;
    }
    const { nom, version } = courbe.moteur;
    if (!vitesses.moteurs?.some((m) => m.nom === nom && m.version === version)) {
      return `Pour la rejouer, il faut le moteur ${nom} ${version}.`;
    }
    return evaluation.pret ? null : 'Pour la rejouer, télécharge le jeu dans « Qualité ».';
  });

  onMount(() => {
    void vitesses.chercherMoteurs();
    void evaluation.lireJeu();
    void courbes.lire();
  });

  const entier = (n: number): string => n.toLocaleString('fr-FR', { maximumFractionDigits: 0 });
  const legende = (c: Couple): string =>
    `${c.experts} experts : ${entier(c.x)} jetons par seconde, ${entier(c.y)} % de réponses justes`;
  const quand = (date: string): string => date.slice(0, 16).replace('T', ' ');

  async function tracer() {
    if (!resume || !moteur) return;
    if (valeurs === null) {
      signaler("Les nombres d'experts sont des entiers séparés par des virgules.", true);
      return;
    }
    rang = 0;
    await courbes.tracer(resume.fichier.parties, moteur, {
      valeurs,
      repetitions: 3,
      prompt: 512,
      generation: 128,
      couchesGpu: null,
      expertsCpu: null,
      questions,
      mode,
    });
  }

  async function rejouer() {
    if (!resume || !courbe) return;
    const { nom, version } = courbe.moteur;
    const recette = recetteDe(courbe);
    rang = 0;
    await courbes.tracer(resume.fichier.parties, { nom, version }, recette);
  }
</script>

<h1>Courbe</h1>
<p class="sous-titre">Qualité contre vitesse, selon le nombre d'experts actifs.</p>

<Panneau titre="Nouvelle courbe" accentue>
  {#if !resume}
    <p class="discret">Ouvre d'abord un modèle : celui de la page « Inspecter » est mesuré ici.</p>
    <div class="actions">
      <Bouton genre="principal" onclick={() => void modele.choisir()}>Ouvrir un modèle</Bouton>
    </div>
  {:else if !experts?.moe}
    <p class="discret">Ce modèle n'est pas un mélange d'experts : il n'y a pas de courbe à tracer.</p>
  {:else if evaluation.jeu && !evaluation.pret}
    <p class="discret">Télécharge d'abord le jeu de test dans la page « Qualité ».</p>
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
    <p class="discret">La vitesse d'abord, puis la qualité, sur les mêmes nombres d'experts. Compte plusieurs minutes.</p>
    {#each essais as tache (tache.id)}
      <TacheEnCours {tache} {signaler} />
    {/each}
    {#if courbes.erreur}<p class="erreur" role="alert">{courbes.erreur}</p>{/if}
    <div class="actions">
      <Bouton genre="principal" desactive={occupe || !moteur} onclick={() => void tracer()}>Tracer la courbe</Bouton>
    </div>
  {/if}
</Panneau>

{#if courbe}
  <div class="suite">
    <ASavoir>
      En haut à droite, c'est mieux : plus juste et plus rapide. Deux points dont les barres se recouvrent ne se
      départagent pas.
    </ASavoir>
  </div>
  <Panneau titre="Courbes gardées">
    <label>
      Courbe
      <select bind:value={rang}>
        {#each courbes.liste as c, i (c.date + c.date_vitesse)}
          <option value={i}>
            {quand(c.date)} · {c.modele.fichier} · {c.qualite.mode === 'chat' ? 'conversation' : 'brute'} ·
            {c.qualite.questions} questions
          </option>
        {/each}
      </select>
    </label>
    <Nuage {couples} {legende} />
    <table>
      <thead>
        <tr>
          <th scope="col">Experts actifs</th>
          <th scope="col" class="nombre">Jetons par seconde</th>
          <th scope="col" class="nombre">Réponses justes</th>
          <th scope="col" class="nombre">Intervalle à 95 %</th>
        </tr>
      </thead>
      <tbody>
        {#each courbe.points as p (p.experts)}
          <tr>
            <th scope="row">{p.experts}</th>
            <td class="nombre">
              {entier(p.vitesse)}
              {#if p.vitesse_etendue}
                <span class="doute">(de {entier(p.vitesse_etendue[0])} à {entier(p.vitesse_etendue[1])})</span>
              {/if}
            </td>
            <td class="nombre">{entier(p.justesse)} %</td>
            <td class="nombre">{entier(p.justesse_bas)} à {entier(p.justesse_haut)} %</td>
          </tr>
        {/each}
      </tbody>
    </table>
    {#if instables.length > 0}
      <p class="doute">
        Vitesse non fiable à {instables.join(', ')} experts actifs : les répétitions s'écartent de plus d'un quart. Ferme
        les autres programmes et trace la courbe à nouveau.
      </p>
    {/if}
    <p class="discret">
      Recette : {courbe.moteur.nom}
      {courbe.moteur.version}, {courbe.vitesse.repetitions} répétitions de {courbe.vitesse.generation} jetons après un
      prompt de {courbe.vitesse.prompt} ; {courbe.qualite.questions} questions. Vitesse mesurée le
      {quand(courbe.date_vitesse)}.
    </p>
    {#if empechement}<p class="discret">{empechement}</p>{/if}
    <div class="actions">
      <Bouton desactive={occupe || empechement !== null} onclick={() => void rejouer()}>Rejouer à l'identique</Bouton>
    </div>
  </Panneau>
  <div class="suite">
    {#if resume && natif !== null && memeModele(resume.fichier.chemin, resume.fichier.taille_octets, courbe)}
      <!-- Une autre courbe ou un autre modèle repart d'un panneau neuf : ni dossier ni réglage ne se mélangent. -->
      {#key `${courbe.date}|${courbe.date_vitesse}|${resume.fichier.chemin}`}
        <Copie {courbe} chemins={resume.fichier.parties} {natif} {signaler} />
      {/key}
    {:else}
      <Panneau titre="Ressortir le modèle">
        <p class="discret">
          Pour en ressortir une copie avec le réglage retenu, ouvre {courbe.modele.fichier} dans « Inspecter »{resume &&
          natif === null
            ? ' : ce fichier ne dit pas son nombre d’experts actifs'
            : ''}.
        </p>
      </Panneau>
    {/if}
  </div>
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
    display: flex;
    flex-wrap: wrap;
    gap: 12px;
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
  table {
    width: 100%;
    border-collapse: collapse;
    margin-top: 12px;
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
