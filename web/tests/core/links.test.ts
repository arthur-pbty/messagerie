import { expect, test } from 'vitest';
import { parts } from '../../src/lib/links.ts';

const link = (href: string) => ({ href });

test.each<[string, ReturnType<typeof parts>]>([
  ['Voir https://a.fr/x?y=1.', ['Voir ', link('https://a.fr/x?y=1'), '.']],
  ['(https://a.fr/b_(c))', ['(', link('https://a.fr/b_(c)'), ')']],
  ['HTTP://A.FR, là', [link('HTTP://A.FR'), ', là']],
  ['https://a.fr\nhttps://b.fr', [link('https://a.fr'), '\n', link('https://b.fr')]],
  ['« https://a.fr/é » !', ['« ', link('https://a.fr/é'), ' » !']],
  ['https://a.fr/?q=quoi?!', [link('https://a.fr/?q=quoi'), '?!']],
  ['rien', ['rien']],
  ['', []],
])('links are found, and nothing else: %s', (text, expected) => {
  expect(parts(text)).toEqual(expected);
});

test.each([
  'javascript:alert(1)',
  'data:text/html,oups',
  'a.fr',
  'ftp://a.fr',
  'https://',
  'https://...',
  'xhttps://a.fr',
  'file:///etc/passwd',
])('%s stays text', (text) => {
  expect(parts(text)).toEqual([text]);
});

test('a link cannot be written backwards', () => {
  expect(parts('https://a.fr/‮rf.b')).toEqual([link('https://a.fr/'), '‮rf.b']);
});

test('a very long text does not freeze the page', () => {
  const start = performance.now();
  parts('https://a.fr/'.padEnd(4_000, '('));
  parts('('.repeat(4_000));
  parts('https://a.fr/'.padEnd(4_000, ')'));
  expect(performance.now() - start).toBeLessThan(200);
});
