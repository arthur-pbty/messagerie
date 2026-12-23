import { createContext } from 'svelte';

/** Le nombre de messages non lus, que chaque titre d'onglet montre. */
export const [getUnread, setUnread] = createContext<() => number>();
