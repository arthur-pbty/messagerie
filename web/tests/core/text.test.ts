import { expect, test } from 'vitest';
import { draw, tiles } from '../../src/lib/lining.ts';
import { dayOf, momentOf, shortDate, suggestions } from '../../src/lib/dates.ts';
import type { Details, Message } from '../../src/core/types.ts';
import { lastSeen, messageFor, sizeOf, summary } from '../../src/lib/messages.ts';

/** Les valeurs de `Error::code` en Rust, et les deux que le navigateur ajoute. */
const CODES = [
  'invalid_name',
  'password_too_short',
  'password_too_long',
  'password_too_common',
  'password_only_name',
  'invalid_account_id',
  'invalid_recovery_code',
  'invalid_message',
  'message_gone',
  'file_too_large',
  'invalid_file',
  'file_gone',
  'storage_full',
  'expired_invitation',
  'own_invitation',
  'already_friends',
  'not_friends',
  'invalid_credentials',
  'session_revoked',
  'expired',
  'rate_limited',
  'network',
  'server',
  'storage',
  'unavailable',
  'stopped',
];

test('every error has its own sentence', () => {
  const sentences = CODES.map((code) => messageFor(code, 'login'));
  expect(new Set(sentences).size).toBe(CODES.length);
  expect(sentences).not.toContain(messageFor('un code inconnu', 'login'));
  for (const sentence of sentences) expect(sentence).toMatch(/^[\p{Lu}].+\.$/u);
});

test('wrong credentials are explained differently on each screen', () => {
  expect(messageFor('invalid_credentials', 'login')).toBe(
    "ID ou mot de passe incorrect. L'ID n'est pas ton nom : il ressemble à K7Q4-9MTX.",
  );
  expect(messageFor('invalid_credentials', 'recover')).toBe('ID ou code de secours incorrect.');
});

test.each([
  [0, "Utilisé à l'instant"],
  [-30, "Utilisé à l'instant"],
  [4 * 60, "Utilisé à l'instant"],
  [12 * 60, 'Utilisé il y a 12 minutes'],
  [3 * 3600, 'Utilisé il y a 3 heures'],
  [26 * 3600, 'Utilisé hier'],
  [9 * 86_400, 'Utilisé il y a 9 jours'],
  [70 * 86_400, 'Utilisé il y a 2 mois'],
  [800 * 86_400, 'Utilisé il y a 2 ans'],
])('last use is easy to read: %i seconds ago', (seconds, sentence) => {
  expect(lastSeen(1_800_000_000 - seconds, 1_800_000_000)).toBe(sentence);
});

test.each<[Details, string]>([
  [{ kind: 'image', type: 'image/png', width: 1, height: 1, preview: '' }, 'Photo'],
  [{ kind: 'video', width: 1, height: 1, preview: '' }, 'Vidéo'],
  [{ kind: 'voice', seconds: 3, bars: [] }, 'Message vocal'],
  [{ kind: 'file' }, 'facture.pdf'],
])('a file is told in a few words: %o', (details, told) => {
  const file = { id: 'f', key: 'k', size: 10, name: 'facture.pdf', ...details };
  const message = { kind: 'file', text: '', file } as Message;
  expect(summary(message)).toBe(told);
  expect(summary({ ...message, text: 'pour toi' })).toBe(`${told} : pour toi`);
  expect(summary({ ...message, kind: 'text', text: 'oui', file: null })).toBe('oui');
  expect(summary({ ...message, kind: 'deleted', file: null })).toBe('Message supprimé');
});

test('each ID draws its own lining', () => {
  const ids = ['K7Q4-9MTX', 'K7Q4-9MTY', '7KQ4-9MTX', '2222-2222', 'ZZZZ-ZZZZ'];
  const drawings = ids.map((id) => draw(tiles(id)));
  expect(new Set(drawings).size).toBe(ids.length);
  expect(draw(tiles('K7Q4-9MTX'))).toBe(drawings[0]);
  expect(tiles('K7Q4-9MTX')).toHaveLength(40);
});

/** Le mercredi 23 décembre 2026 à 14 h 05, ici. */
const NOW = new Date(2026, 11, 23, 14, 5).getTime() / 1000;

test.each([
  [new Date(2026, 11, 23, 0, 0), "Aujourd'hui", '00:00'],
  [new Date(2026, 11, 23, 14, 6), "Aujourd'hui", '14:06'],
  [new Date(2026, 11, 22, 23, 59), 'Hier', 'hier'],
  [new Date(2026, 11, 17, 8, 30), 'Jeudi', 'jeudi'],
  [new Date(2026, 11, 16, 8, 30), 'Mercredi 16 décembre', '16 déc.'],
  [new Date(2026, 0, 1, 8, 30), 'Jeudi 1 janvier', '1 janv.'],
  [new Date(2025, 11, 31, 8, 30), '31 décembre 2025', '31/12/2025'],
])('%s is « %s », or « %s » in the list', (date, day, short) => {
  expect(dayOf(date.getTime() / 1000, NOW)).toBe(day);
  expect(shortDate(date.getTime() / 1000, NOW)).toBe(short);
});

test.each([
  [new Date(2026, 11, 23, 20, 0), "aujourd'hui à 20:00"],
  [new Date(2026, 11, 24, 0, 5), 'demain à 0:05'],
  [new Date(2026, 11, 22, 8, 0), 'hier à 8:00'],
  [new Date(2026, 11, 28, 8, 0), 'le lundi 28 décembre à 8:00'],
  [new Date(2027, 0, 4, 18, 30), 'le lundi 4 janvier 2027 à 18:30'],
])('%s is told as « %s »', (date, told) => {
  // L'heure ne va jamais seule à la ligne.
  expect(momentOf(date.getTime() / 1000, NOW)).toBe(told.replace(' à ', ' à\u00a0'));
});

const TONIGHT = 'Ce soir à 20:00';
const TOMORROW = 'Demain à 8:00';
const MONDAY = 'Lundi à 8:00';

test.each<[now: Date, suggested: [label: string, at: Date][]]>([
  [
    new Date(2026, 11, 23, 7, 0),
    [
      [TONIGHT, new Date(2026, 11, 23, 20)],
      [TOMORROW, new Date(2026, 11, 24, 8)],
      [MONDAY, new Date(2026, 11, 28, 8)],
    ],
  ],
  // Trop près de 20 heures pour le proposer.
  [
    new Date(2026, 11, 23, 19, 45),
    [
      [TOMORROW, new Date(2026, 11, 24, 8)],
      [MONDAY, new Date(2026, 11, 28, 8)],
    ],
  ],
  [
    new Date(2026, 11, 31, 23, 59),
    [
      [TOMORROW, new Date(2027, 0, 1, 8)],
      [MONDAY, new Date(2027, 0, 4, 8)],
    ],
  ],
  // Pour qui n'est pas encore couché, « demain » serait ambigu.
  [
    new Date(2026, 11, 24, 0, 30),
    [
      ['Ce matin à 8:00', new Date(2026, 11, 24, 8)],
      [TONIGHT, new Date(2026, 11, 24, 20)],
      [MONDAY, new Date(2026, 11, 28, 8)],
    ],
  ],
  // Un dimanche, lundi et demain sont le même jour.
  [
    new Date(2026, 11, 27, 12, 0),
    [
      [TONIGHT, new Date(2026, 11, 27, 20)],
      [TOMORROW, new Date(2026, 11, 28, 8)],
    ],
  ],
  [
    new Date(2026, 11, 28, 12, 0),
    [
      [TONIGHT, new Date(2026, 11, 28, 20)],
      [TOMORROW, new Date(2026, 11, 29, 8)],
      ['Lundi prochain à 8:00', new Date(2027, 0, 4, 8)],
    ],
  ],
])('suggestions make sense at any hour: %s', (now, suggested) => {
  expect(suggestions(now).map(({ label, at }) => [label, at])).toEqual(suggested);
});

test('the night the clocks change, tomorrow at 8:00 is still 8:00', () => {
  // Les essais tournent à l'heure de Paris : cette nuit-là n'a que 23 heures.
  const now = new Date(2027, 2, 27, 10, 0);
  const tomorrow = suggestions(now).find(({ label }) => label === TOMORROW)!.at;
  expect(tomorrow.getHours()).toBe(8);
  expect((tomorrow.getTime() - now.getTime()) / 3_600_000).toBe(21);
});

test('sizes are short, and never fall between two units', () => {
  const MIB = 1024 * 1024;
  const sizes = [0, 1, 999, 1_024, 1_536, 1_023_500, MIB - 1, 1.24 * MIB, 48.6 * MIB, 5 * 1024 * MIB];
  expect(sizes.map((bytes) => sizeOf(bytes).replaceAll(/\s/g, ' '))).toEqual([
    '0 octet',
    '1 octet',
    '999 octets',
    '1 Ko',
    '1,5 Ko',
    '1 000 Ko',
    '1 Mo',
    '1,2 Mo',
    '49 Mo',
    '5 Go',
  ]);
});
