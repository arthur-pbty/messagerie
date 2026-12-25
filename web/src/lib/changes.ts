//! Ce que `Change::apply` fait en Rust, pour les messages déjà à l'écran.

import type { Change, Message } from '../core/types.ts';

const DELETED = {
  kind: 'deleted',
  text: '',
  file: null,
  call: null,
  timer: null,
  lasts: null,
  edited: false,
  replyTo: null,
  reactions: [] as Message['reactions'],
} as const;

/** On ne modifie et ne supprime que ce qu'on a écrit. */
export function changed<M extends Message>(message: M, change: Change): M {
  if (message.id !== change.message || message.kind === 'deleted') return message;
  const { fromMe } = change;
  if (change.kind === 'reaction') {
    const { emoji } = change;
    const others = message.reactions.filter((reaction) => reaction.fromMe !== fromMe);
    const reactions = emoji === null ? others : [...others, { fromMe, emoji }];
    // L'ami d'abord.
    return { ...message, reactions: reactions.sort((a, b) => +a.fromMe - +b.fromMe) };
  }
  if (message.fromMe !== fromMe) return message;
  return change.kind === 'edited'
    ? { ...message, kind: 'text', text: change.text, file: null, edited: true }
    : { ...message, ...DELETED };
}
