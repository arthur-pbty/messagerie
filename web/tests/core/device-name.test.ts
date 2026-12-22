import { expect, test } from 'vitest';
import { deviceName } from '../../src/lib/device-name.ts';

const SAFARI = 'AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.1';
const CHROME = 'AppleWebKit/537.36 (KHTML, like Gecko) Chrome/159.0.0.0';
const IPHONE = 'Mozilla/5.0 (iPhone; CPU iPhone OS 18_7 like Mac OS X)';
const MAC = 'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7)';
const ANDROID = 'Mozilla/5.0 (Linux; Android 10; K)';
const WINDOWS = 'Mozilla/5.0 (Windows NT 10.0; Win64; x64)';

test.each([
  [`Mozilla/5.0 (X11; Linux x86_64) ${CHROME} Safari/537.36`, 'Chrome sur Linux'],
  [`Mozilla/5.0 (X11; CrOS x86_64 14541.0.0) ${CHROME} Safari/537.36`, 'Chrome sur ChromeOS'],
  [`${ANDROID} ${CHROME} Mobile Safari/537.36`, 'Chrome sur Android'],
  [`${IPHONE} ${SAFARI} Mobile/15E148 Safari/604.1`, 'Safari sur iPhone'],
  [`${IPHONE} AppleWebKit/605.1.15 CriOS/159.0 Mobile/15E148 Safari/604.1`, 'Chrome sur iPhone'],
  [`${MAC} ${SAFARI} Safari/605.1.15`, 'Safari sur Mac'],
  [`${WINDOWS} ${CHROME} Safari/537.36 Edg/159.0.0.0`, 'Edge sur Windows'],
  [`${WINDOWS} ${CHROME} Safari/537.36 OPR/125.0.0.0`, 'Opera sur Windows'],
  [`${ANDROID} ${CHROME} SamsungBrowser/29.0 Mobile Safari/537.36`, 'Samsung Internet sur Android'],
  ['Mozilla/5.0 (Android 16; Mobile; rv:148.0) Gecko/148.0 Firefox/148.0', 'Firefox sur Android'],
  ['Mozilla/5.0 (X11; Linux x86_64) Inconnu/1.0', 'Navigateur sur Linux'],
  ['curl/8.17.0', 'Navigateur'],
  ['', 'Navigateur'],
])('device names are readable: %s', (userAgent, name) => {
  expect(deviceName(userAgent, 0)).toBe(name);
});

test('an iPad pretending to be a Mac is recognised by its touch screen', () => {
  expect(deviceName(`${MAC} ${SAFARI} Safari/605.1.15`, 5)).toBe('Safari sur iPad');
});
