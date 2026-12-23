import type { Conversation } from '../core/types.ts';

/** Le nom sous lequel la personne connaît son ami. */
export const nameOf = ({ nickname, name }: Conversation): string => nickname ?? name;
