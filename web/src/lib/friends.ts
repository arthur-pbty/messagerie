import type { Conversation } from '../core/types.ts';

/** Le nom sous lequel la personne connaît son ami. */
export const nameOf = ({ nickname, name }: Conversation): string => nickname ?? name;

/** `true` si un autre ami est affiché sous le même nom : il faut aussi son ID. */
export const isAmbiguous = (one: Conversation, all: Conversation[]): boolean =>
  all.some((other) => other.id !== one.id && nameOf(other) === nameOf(one));
