<!--
  Inspecter : désigner un fichier GGUF et lire ce qu'il contient. Rien n'est écrit dans le fichier.
-->
<script lang="ts">
  import { ASavoir, Bouton, Panneau, SousOnglets, ZoneDepot } from 'aria-interface';
  import { bits, court, entier, lignesDuResume, parametres, taille, template } from '../affichage';
  import { modele } from '../modele.svelte';

  const onglets = [
    { id: 'resume', titre: 'Résumé' },
    { id: 'tenseurs', titre: 'Tenseurs' },
    { id: 'metadonnees', titre: 'Métadonnées' },
    { id: 'template', titre: 'Template' },
  ];
  const commentaires: Record<string, string> = {
    resume: "Chaque valeur d'architecture est suivie de la clé du fichier d'où elle vient. Rien n'est deviné.",
    tenseurs: 'Les poids ne sont jamais chargés : ces chiffres viennent de leur description en tête du fichier.',
    metadonnees: 'Les clés du fichier, dans son ordre. Une valeur longue est coupée à l’affichage.',
    template: 'Le texte qui met une conversation en forme pour ce modèle.',
  };
  let onglet = $state('resume');

  const resume = $derived(modele.resume);
  const lignes = $derived(resume ? lignesDuResume(resume) : []);
  const cles = $derived(resume ? Object.entries(resume.metadonnees) : []);
  const gabarit = $derived(resume ? template(resume) : null);

  // Tout ce qui est déposé va ensemble : les parties d'un modèle découpé, ou un seul modèle.
  function deposer(chemins: string[]) {
    void modele.ouvrir(chemins);
  }
</script>

<ZoneDepot texte="Dépose un fichier GGUF ici" {deposer}>
  <!-- La zone de dépôt n'espace pas son contenu comme la page : sans cette pile, le sous-titre colle au titre. -->
  <div class="pile">
    <h1>Inspecter</h1>
    <p class="sous-titre">Ce qu'un modèle contient, sans le modifier.</p>

    <Panneau titre="Modèle" accentue>
      <p class="discret">
        Choisis un fichier GGUF, ou dépose-le sur la fenêtre. Pour un modèle découpé, prends toutes ses parties ensemble.
        Rien n'est ouvert qu'en lecture.
      </p>
      {#if resume}
        <p class="code chemin">{resume.fichier.chemin}</p>
        {#if resume.fichier.parties.length > 1}
          <p class="discret">Modèle découpé : {resume.fichier.parties.length} parties réunies.</p>
        {/if}
      {/if}
      {#if modele.chargement}<p role="status">Lecture de l'en-tête…</p>{/if}
      {#if modele.erreur}<p class="erreur" role="alert">{modele.erreur}</p>{/if}
      <div class="actions">
        <Bouton genre="principal" desactive={modele.chargement} onclick={() => void modele.choisir()}>
          Ouvrir un modèle
        </Bouton>
      </div>
    </Panneau>

    {#if resume}
      <div class="onglets">
        <SousOnglets {onglets} bind:actif={onglet} />
      </div>
      <ASavoir>{commentaires[onglet]}</ASavoir>

      <!-- Sur tous les onglets : un avertissement porte aussi sur les tenseurs (modèle découpé, type inconnu). -->
      {#if resume.avertissements.length > 0}
        <Panneau titre="À noter">
          <ul>
            {#each resume.avertissements as avertissement (avertissement)}
              <li>{avertissement}</li>
            {/each}
          </ul>
        </Panneau>
      {/if}

      {#if onglet === 'resume'}
        <Panneau titre="Fiche du modèle">
          <table>
            <tbody>
              {#each lignes as ligne (ligne.nom)}
                <tr>
                  <th scope="row">{ligne.nom}</th>
                  <td>{ligne.valeur}</td>
                  <td class="code discret">{ligne.cle ?? ''}</td>
                </tr>
              {/each}
            </tbody>
          </table>
        </Panneau>
      {:else if onglet === 'tenseurs'}
        <Panneau titre="Par type">
          <table>
            <thead>
              <tr>
                <th scope="col">Type</th>
                <th scope="col" class="nombre">Tenseurs</th>
                <th scope="col" class="nombre">Paramètres</th>
                <th scope="col" class="nombre">Taille</th>
                <th scope="col" class="nombre">Bits par poids</th>
              </tr>
            </thead>
            <tbody>
              {#each resume.tenseurs.par_type as ligne (ligne.id)}
                <tr>
                  <th scope="row" class="code">{ligne.type}</th>
                  <td class="nombre">{entier(ligne.nombre)}</td>
                  <td class="nombre">{parametres(ligne.parametres)}</td>
                  <td class="nombre">{taille(ligne.octets, ligne.exacts)}</td>
                  <td class="nombre">{bits(ligne.bits_par_poids)}</td>
                </tr>
              {/each}
            </tbody>
          </table>
        </Panneau>
        <Panneau titre="Blocs">
          <p class="discret">{entier(resume.blocs.nombre_dans_les_tenseurs)} blocs décrits par les tenseurs.</p>
          <table>
            <tbody>
              {#each resume.blocs.classes as classe (classe.blocs)}
                <tr>
                  <th scope="row">{classe.blocs}</th>
                  <td class="nombre">{entier(classe.nombre)}</td>
                  <td class="code">{classe.tenseurs.join(', ')}</td>
                </tr>
              {/each}
            </tbody>
          </table>
          {#if resume.blocs.hors_blocs.length > 0}
            <p class="discret">Hors blocs : <span class="code">{resume.blocs.hors_blocs.join(', ')}</span></p>
          {/if}
        </Panneau>
      {:else if onglet === 'metadonnees'}
        <Panneau titre={`${entier(cles.length)} clés`}>
          <table>
            <tbody>
              {#each cles as [cle, valeur] (cle)}
                <tr>
                  <th scope="row" class="code">{cle}</th>
                  <td class="code">{court(valeur)}</td>
                </tr>
              {/each}
            </tbody>
          </table>
        </Panneau>
      {:else}
        <Panneau titre="Template de chat">
          {#if gabarit}
            <pre class="code">{gabarit}</pre>
          {:else}
            <p class="discret">Ce fichier n'en porte pas.</p>
          {/if}
        </Panneau>
      {/if}
    {/if}
  </div>
</ZoneDepot>

<style>
  .pile {
    display: flex;
    flex-direction: column;
    gap: 16px;
  }
  .onglets {
    margin-top: 18px;
  }
  .actions {
    display: flex;
    justify-content: flex-end;
    margin-top: 16px;
  }
  .chemin,
  td,
  th {
    overflow-wrap: anywhere;
  }
  .erreur {
    color: var(--orange);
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
    vertical-align: top;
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
  pre {
    margin: 0;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
</style>
