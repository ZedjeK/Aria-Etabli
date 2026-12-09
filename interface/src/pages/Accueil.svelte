<!--
  L'accueil d'Etabli tant qu'aucune fonction de modèle n'est portée : il dit ce que fait cette version, et où sont les
  données. Aucun bouton d'action, donc aucun panneau accentué.
-->
<script lang="ts">
  import { ASavoir, Panneau, type Identite } from 'aria-interface';

  interface Props {
    identite: Identite | null;
  }

  let { identite }: Props = $props();
</script>

<h1>Accueil</h1>
{#if identite}<p class="sous-titre">{identite.promesse}</p>{/if}

<ASavoir>Cette version pose les bases de l'appli : elle n'ouvre pas encore de modèle.</ASavoir>

<Panneau titre="Dossier de données">
  <p>Réglages, journal, sauvegardes et cache de l'interface : tout ce qu'Etabli garde est ici.</p>
  {#if identite}<p class="code discret">{identite.dossier}</p>{/if}
</Panneau>
