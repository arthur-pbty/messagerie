//! Ce que l'appareil garde sur son disque, chiffré.
//!
//! La clé n'est pas extractible : même un code malveillant dans la page ne peut
//! pas la lire pour l'emporter.

const DATABASE = 'messagerie';
const STORE = 'device';
const IV_BYTES = 12;

type Sealed = { iv: Uint8Array<ArrayBuffer>; data: ArrayBuffer };

export class DeviceStorage {
  private constructor(
    private readonly database: IDBDatabase,
    private key: CryptoKey | undefined,
  ) {}

  static async open(): Promise<DeviceStorage> {
    const opening = indexedDB.open(DATABASE, 1);
    opening.onupgradeneeded = () => opening.result.createObjectStore(STORE);
    const database = await result(opening);
    const key = await result(database.transaction(STORE).objectStore(STORE).get('key'));
    return new DeviceStorage(database, key);
  }

  /** `undefined` si rien n'est enregistré, ou si c'est abîmé. */
  async read(): Promise<Uint8Array | undefined> {
    const request = this.database.transaction(STORE).objectStore(STORE).get('state');
    const sealed: Sealed | undefined = await result(request);
    if (!sealed || !this.key) return undefined;
    try {
      const { iv, data } = sealed;
      return new Uint8Array(await crypto.subtle.decrypt({ name: 'AES-GCM', iv }, this.key, data));
    } catch {
      return undefined;
    }
  }

  async write(state: Uint8Array<ArrayBuffer>): Promise<void> {
    this.key ??= await crypto.subtle.generateKey({ name: 'AES-GCM', length: 256 }, false, [
      'encrypt',
      'decrypt',
    ]);
    const iv = crypto.getRandomValues(new Uint8Array(IV_BYTES));
    const data = await crypto.subtle.encrypt({ name: 'AES-GCM', iv }, this.key, state);
    const sealed: Sealed = { iv, data };
    await this.change((store) => {
      store.put(this.key, 'key');
      store.put(sealed, 'state');
    });
  }

  async erase(): Promise<void> {
    await this.change((store) => store.clear());
    this.key = undefined;
  }

  /** Rend la main une fois les données vraiment sur le disque. */
  private change(apply: (store: IDBObjectStore) => void): Promise<void> {
    const transaction = this.database.transaction(STORE, 'readwrite', { durability: 'strict' });
    apply(transaction.objectStore(STORE));
    return new Promise((resolve, reject) => {
      transaction.oncomplete = () => resolve();
      transaction.onabort = () => reject(transaction.error);
    });
  }
}

function result<T>(request: IDBRequest<T>): Promise<T> {
  return new Promise((resolve, reject) => {
    request.onsuccess = () => resolve(request.result);
    request.onerror = () => reject(request.error);
  });
}
