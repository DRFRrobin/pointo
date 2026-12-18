<script>
  // Montant qui glisse vers sa nouvelle valeur quand elle change (solde après une saisie, par
  // exemple). À l'arrivée, c'est le texte exact calculé par Pointo qui est affiché.
  import { Tween } from "svelte/motion";
  import { cubicOut } from "svelte/easing";
  import { montantCourt } from "./lib/format.js";
  import { duree } from "./lib/reglages.svelte.js";
  import { untrack } from "svelte";

  let { centimes = 0, texte = "" } = $props();
  const valeur = new Tween(untrack(() => centimes), { easing: cubicOut });
  $effect(() => {
    valeur.set(centimes, { duration: duree(450) });
  });
  const suffixe = $derived(/[^\d\s,.]+$/.exec(texte.trim())?.[0] ?? "");
</script>

<span class:negatif={centimes < 0}>{valeur.current === centimes ? texte : `${montantCourt(Math.round(valeur.current))}${suffixe ? ` ${suffixe}` : ""}`}</span>
