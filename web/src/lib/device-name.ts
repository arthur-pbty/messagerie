//! Nom d'un appareil dans la liste de ceux qui sont connectés.

// L'ordre compte : presque tous se font aussi passer pour Chrome ou Safari.
const BROWSERS: [RegExp, string][] = [
  [/Edg(A|iOS)?\//, 'Edge'],
  [/OPR\//, 'Opera'],
  [/SamsungBrowser\//, 'Samsung Internet'],
  [/(Firefox|FxiOS)\//, 'Firefox'],
  [/(Chrome|CriOS)\//, 'Chrome'],
  [/Safari\//, 'Safari'],
];

const SYSTEMS: [RegExp, string][] = [
  [/iPhone/, 'iPhone'],
  [/iPad/, 'iPad'],
  [/Android/, 'Android'],
  [/Windows/, 'Windows'],
  [/CrOS/, 'ChromeOS'],
  [/Macintosh/, 'Mac'],
  [/Linux/, 'Linux'],
];

export function deviceName(userAgent: string, touchPoints: number): string {
  const browser = find(BROWSERS, userAgent) ?? 'Navigateur';
  let system = find(SYSTEMS, userAgent);
  // Un iPad se présente comme un Mac, mais aucun Mac n'a d'écran tactile.
  if (system === 'Mac' && touchPoints > 1) system = 'iPad';
  return system ? `${browser} sur ${system}` : browser;
}

function find(known: [RegExp, string][], userAgent: string): string | undefined {
  return known.find(([pattern]) => pattern.test(userAgent))?.[1];
}
