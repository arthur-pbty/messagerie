//! Ce que le navigateur garde sur le disque.

export const EXTRACTABLE_KEY = 'clé extractible';

/** Tout, mis bout à bout. */
export async function everythingStored(): Promise<string> {
  let stored = '';
  for (const { name } of await indexedDB.databases()) {
    const database = await result(indexedDB.open(name!));
    for (const store of database.objectStoreNames) {
      const values = await result(database.transaction(store).objectStore(store).getAll());
      stored += values.map(flatten).join('');
    }
    database.close();
  }
  return stored + JSON.stringify(Object.entries(localStorage)).slice(2, -2);
}

export function contains(stored: string, text: string): boolean {
  return stored.includes(latin1(new TextEncoder().encode(text)));
}

export function result<T>(request: IDBRequest<T>): Promise<T> {
  return new Promise((resolve, reject) => {
    request.onsuccess = () => resolve(request.result);
    request.onerror = () => reject(request.error);
  });
}

function flatten(value: unknown): string {
  if (value instanceof CryptoKey) return value.extractable ? EXTRACTABLE_KEY : '';
  if (value instanceof ArrayBuffer) return latin1(new Uint8Array(value));
  if (ArrayBuffer.isView(value)) return latin1(new Uint8Array(value.buffer));
  if (typeof value === 'object' && value) return Object.values(value).map(flatten).join('');
  return latin1(new TextEncoder().encode(String(value)));
}

function latin1(bytes: Uint8Array): string {
  return Array.from(bytes, (byte) => String.fromCharCode(byte)).join('');
}
