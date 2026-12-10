<!--
  La fenêtre d'Aria Etabli : le socle (Fenetre) apporte le menu latéral, le décor, la barre de titre, le bandeau
  de mise à jour, le Journal et les Paramètres ; l'appli donne son logo, ses familles de pages, ses pastilles d'état
  et ses pages.
-->
<script lang="ts">
  import { Fenetre, type Famille, type MotifFond } from 'aria-interface';
  import logo from './logo.svg';
  import Accueil from './pages/Accueil.svelte';
  import Compromis from './pages/Compromis.svelte';
  import Inspecter from './pages/Inspecter.svelte';
  import Mesurer from './pages/Mesurer.svelte';
  import Qualite from './pages/Qualite.svelte';

  const familles: Famille[] = [
    {
      titre: 'Travail',
      pages: [
        { id: 'accueil', titre: 'Accueil' },
        { id: 'inspecter', titre: 'Inspecter' },
        { id: 'mesurer', titre: 'Mesurer' },
        { id: 'qualite', titre: 'Qualité' },
        { id: 'courbe', titre: 'Courbe' },
      ],
    },
  ];

  // Le fond animé de la fiche : des « cases-experts », comme le routeur d'un mélange d'experts. Chaque case traverse
  // la zone en s'allumant et en s'éteignant, avec un rythme et un départ tirés au hasard à chaque passage.
  const motif: MotifFond = ({ contexte, x, y, taille, avance, couleur, ratio, hasard }) => {
    const cote = taille * 5;
    const [depart = 0, rythme = 0] = hasard.valeurs;
    const allumage = Math.max(0, Math.sin((avance * (2 + rythme * 4) + depart) * Math.PI * 2));

    contexte.fillStyle = couleur;
    contexte.globalAlpha = 0.08 + 0.5 * allumage;
    contexte.fillRect(x - cote / 2, y - cote / 2, cote, cote);

    contexte.strokeStyle = couleur;
    contexte.lineWidth = ratio;
    contexte.globalAlpha = 0.45;
    contexte.strokeRect(x - cote / 2, y - cote / 2, cote, cote);
  };
</script>

<Fenetre {logo} {familles} pastilles={[]} {motif}>
  {#snippet contenu(page, outils)}
    {#if page === 'accueil'}
      <Accueil identite={outils.identite} />
    {:else if page === 'inspecter'}
      <Inspecter />
    {:else if page === 'mesurer'}
      <Mesurer signaler={outils.signaler} />
    {:else if page === 'qualite'}
      <Qualite signaler={outils.signaler} />
    {:else if page === 'courbe'}
      <Compromis signaler={outils.signaler} />
    {/if}
  {/snippet}
</Fenetre>
