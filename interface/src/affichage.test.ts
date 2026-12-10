import { describe, expect, it } from 'vitest';
import type { Resume } from './api';
import { bits, court, lignesDuResume, parametres, taille, template } from './affichage';

/** Les séparateurs français sont des espaces insécables : les tests lisent des espaces ordinaires. */
const lisible = (texte: string): string => texte.replace(/\s/g, ' ');

function resume(moe: boolean): Resume {
  const absent = { valeur: null, cle: null };
  return {
    fichier: { chemin: 'm.gguf', parties: ['m.gguf'], taille_octets: 10, version_gguf: 3, alignement: 32, debut_donnees: 0 },
    general: {
      nom: 'Essai',
      architecture: 'zzz',
      prefixe_des_cles: 'zzz.',
      etiquette_de_taille: null,
      type_de_fichier: { id: 15, nom: 'Q4_K_M' },
    },
    architecture: { blocs: { valeur: 2, cle: 'zzz.block_count' }, contexte: absent, dimension_embedding: absent },
    experts: {
      moe,
      totaux: { valeur: 128, cle: 'zzz.expert_count' },
      actifs: { valeur: 8, cle: 'zzz.expert_used_count' },
      partages: absent,
    },
    tokenizer: {
      modele: 'gpt2',
      taille_vocabulaire: 262144,
      template_de_chat: { present: true, caracteres: 12, autres_modeles: ['outils'] },
    },
    tenseurs: {
      nombre: 1,
      parametres: 25_300_000_000,
      octets: 2048,
      octets_exacts: false,
      bits_par_poids: 3.063,
      par_type: [],
    },
    blocs: { nombre_dans_les_tenseurs: 2, classes: [], hors_blocs: [] },
    metadonnees: { 'tokenizer.chat_template': '{{ bonjour }}' },
    avertissements: [],
  };
}

describe('les nombres', () => {
  it('se disent en milliards, en millions ou en entier', () => {
    expect(lisible(parametres(25_300_000_000))).toBe('25,30 milliards');
    expect(lisible(parametres(1_500_000))).toBe('1,5 millions');
    expect(lisible(parametres(4096))).toBe('4 096');
  });

  it('une taille déduite porte un tilde', () => {
    expect(taille(2048, false).startsWith('~')).toBe(true);
    expect(taille(2048).startsWith('~')).toBe(false);
  });

  it('des bits par poids absents donnent un tiret', () => {
    expect(bits(null)).toBe('–');
    expect(bits(32)).toBe('32,00');
  });
});

describe('une valeur de métadonnée', () => {
  it('tient sur une ligne et se coupe quand elle est longue', () => {
    expect(court('a\nb')).toBe('a\\nb');
    expect(court('x'.repeat(500))).toHaveLength(100);
  });

  it("d'un tableau, dit le vrai nombre et un aperçu", () => {
    const texte = lisible(court({ tableau: 'STRING', nombre: 20, apercu: ['a', 'b'] }));
    expect(texte).toBe('[20 × STRING] « a », « b », …');
  });
});

describe('le résumé', () => {
  it('donne les experts avec la clé de chacun', () => {
    const lignes = lignesDuResume(resume(true));
    const actifs = lignes.find((l) => l.nom === 'Experts actifs');
    expect(actifs).toEqual({ nom: 'Experts actifs', valeur: '8', cle: 'zzz.expert_used_count' });
    expect(lignes.find((l) => l.nom === 'Experts partagés')?.valeur).toBe('non indiqué dans le fichier');
  });

  it("dit qu'un modèle dense n'a pas d'experts", () => {
    const lignes = lignesDuResume(resume(false));
    expect(lignes.find((l) => l.nom === 'Experts')?.valeur).toBe('aucun : modèle dense');
    expect(lignes.some((l) => l.nom === 'Experts actifs')).toBe(false);
  });

  it('a des noms de ligne uniques, et le template du fichier', () => {
    const noms = lignesDuResume(resume(true)).map((l) => l.nom);
    expect(new Set(noms).size).toBe(noms.length);
    expect(template(resume(true))).toBe('{{ bonjour }}');
  });
});
