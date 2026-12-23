//! Les dates des messages. Toutes sont en secondes depuis 1970.

const DAY_MILLISECONDS = 24 * 3600 * 1_000;

const format = (options: Intl.DateTimeFormatOptions) => {
  const { format } = new Intl.DateTimeFormat('fr', options);
  return (at: number) => format(1_000 * at);
};
const weekday = format({ weekday: 'long' });
const thisYear = format({ weekday: 'long', day: 'numeric', month: 'long' });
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

/** Compte les minuits, pas les heures : hier soir n'est pas aujourd'hui. */
function daysBetween(at: number, now: number): number {
  return Math.round((midnight(now) - midnight(at)) / DAY_MILLISECONDS);
}

const midnight = (at: number) => new Date(1_000 * at).setHours(0, 0, 0, 0);
const sameYear = (a: number, b: number) =>
  new Date(1_000 * a).getFullYear() === new Date(1_000 * b).getFullYear();
const capitalized = (text: string) => text[0]!.toUpperCase() + text.slice(1);
