import { createContext } from 'svelte';

/** Le nombre de messages non lus, que chaque titre d'onglet montre. */
export const [getUnread, setUnread] = createContext<() => number>();

/** Quelqu'un appelle : chaque titre d'onglet le dit, sans dire qui. */
export const [getRinging, setRinging] = createContext<() => boolean>();
