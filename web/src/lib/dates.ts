//! Les dates des messages. Toutes sont en secondes depuis 1970.

const DAY_MILLISECONDS = 24 * 3600 * 1_000;

const format = (options: Intl.DateTimeFormatOptions) => {
  const { format } = new Intl.DateTimeFormat('fr', options);
  return (at: number) => format(1_000 * at);
};
const weekday = format({ weekday: 'long' });
const thisYear = format({ weekday: 'long', day: 'numeric', month: 'long' });
const anotherYear = format({ weekday: 'long', day: 'numeric', month: 'long', year: 'numeric' });
const longAgo = format({ day: 'numeric', month: 'long', year: 'numeric' });
const thisYearShort = format({ day: 'numeric', month: 'short' });
const longAgoShort = format({ day: '2-digit', month: '2-digit', year: 'numeric' });

/** « 14:05 » */
export const timeOf = format({ hour: '2-digit', minute: '2-digit' });

/** Le jour d'un message, en titre dans la discussion. */
export function dayOf(at: number, now: number): string {
  const days = daysBetween(at, now);
  if (days <= 0) return "Aujourd'hui";
  if (days === 1) return 'Hier';
  if (days < 7) return capitalized(weekday(at));
  return sameYear(at, now) ? capitalized(thisYear(at)) : longAgo(at);
}

/** La même chose en quelques lettres, pour la liste. */
export function shortDate(at: number, now: number): string {
  const days = daysBetween(at, now);
  if (days <= 0) return timeOf(at);
  if (days === 1) return 'hier';
  if (days < 7) return weekday(at);
  return sameYear(at, now) ? thisYearShort(at) : longAgoShort(at);
}

/** « demain à 8:00 », « le lundi 28 décembre à 8:00 » */
export function momentOf(at: number, now: number): string {
  const date = new Date(1_000 * at);
  const time = `${date.getHours()}:${String(date.getMinutes()).padStart(2, '0')}`;
  const near = { [-1]: 'demain', 0: "aujourd'hui", 1: 'hier' }[daysBetween(at, now)];
  const day = near ?? `le ${sameYear(at, now) ? thisYear(at) : anotherYear(at)}`;
  // L'heure ne va jamais seule à la ligne.
  return `${day} à\u00a0${time}`;
}

export type Suggestion = { label: string; at: Date };

/** En heures. Avant, la nuit d'hier n'est pas finie. */
const DAWN = 5;
/** En minutes depuis minuit. Après, « ce soir » serait trop proche. */
const LATEST_FOR_TONIGHT = 19 * 60 + 30;

/** Les heures à proposer pour un message programmé, de la plus proche à la plus lointaine. */
export function suggestions(now: Date): Suggestion[] {
  const on = (days: number, hour: number) =>
    new Date(now.getFullYear(), now.getMonth(), now.getDate() + days, hour);
  // De 1 à 7 jours. Le dimanche, lundi est déjà « demain ».
  const toMonday = ((7 - now.getDay()) % 7) + 1;
  const isNight = now.getHours() < DAWN;
  const minutes = 60 * now.getHours() + now.getMinutes();
  const all: (Suggestion | false)[] = [
    isNight && { label: 'Ce matin à 8:00', at: on(0, 8) },
    minutes <= LATEST_FOR_TONIGHT && { label: 'Ce soir à 20:00', at: on(0, 20) },
    !isNight && { label: 'Demain à 8:00', at: on(1, 8) },
    toMonday > 1 && {
      label: toMonday === 7 ? 'Lundi prochain à 8:00' : 'Lundi à 8:00',
      at: on(toMonday, 8),
    },
  ];
  return all.filter((one) => one !== false);
}

/** Comme l'écrit un champ `datetime-local`, à l'heure d'ici. */
export function toField(at: Date): string {
  const two = (value: number) => String(value).padStart(2, '0');
  const day = [at.getFullYear(), two(at.getMonth() + 1), two(at.getDate())].join('-');
  return `${day}T${two(at.getHours())}:${two(at.getMinutes())}`;
}

/** Compte les minuits, pas les heures : hier soir n'est pas aujourd'hui. */
function daysBetween(at: number, now: number): number {
  return Math.round((midnight(now) - midnight(at)) / DAY_MILLISECONDS);
}

const midnight = (at: number) => new Date(1_000 * at).setHours(0, 0, 0, 0);
const sameYear = (a: number, b: number) =>
  new Date(1_000 * a).getFullYear() === new Date(1_000 * b).getFullYear();
const capitalized = (text: string) => text[0]!.toUpperCase() + text.slice(1);
