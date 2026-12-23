//! Ce que l'appareil garde sur son disque, chiffré.
//!
//! La clé n'est pas extractible : même un code malveillant dans la page ne peut
//! pas la lire pour l'emporter.

const DATABASE = 'messagerie';
const STORE = 'device';
/** Les deux seules valeurs en clair : la clé, et l'onglet qui a écrit en dernier. */
const KEY = 'key';
const OWNER = 'owner';
const IV_BYTES = 12;

type Sealed = { iv: Uint8Array<ArrayBuffer>; data: ArrayBuffer };
type Records = Map<string, Uint8Array<ArrayBuffer> | undefined>;

export class DeviceStorage {
  private readonly tab = crypto.randomUUID();

  private constructor(
    private readonly database: IDBDatabase,
    private key: CryptoKey | undefined,
    /** Le dernier `OWNER` connu. S'il a changé, un autre onglet a pris la main. */
    private owner: string | undefined,
  ) {}

  static async open(): Promise<DeviceStorage> {
    const opening = indexedDB.open(DATABASE, 1);
    opening.onupgradeneeded = () => opening.result.createObjectStore(STORE);
    const database = await result(opening);
    // Laisse la place à une version plus récente de l'app.
    database.onversionchange = () => database.close();
    const store = database.transaction(STORE).objectStore(STORE);
    const [key, owner] = await Promise.all([result(store.get(KEY)), result(store.get(OWNER))]);
    const storage = new DeviceStorage(database, key, owner);
    // Un appareil plein refuse même ça, mais ne doit pas empêcher de lire.
    await storage.write(new Map()).catch((error) => console.error(error));
    return storage;
  }

  /** `undefined` si rien n'est enregistré, ou si c'est abîmé. */
  async read(name: string): Promise<Uint8Array | undefined> {
    const request = this.database.transaction(STORE).objectStore(STORE).get(name);
    const sealed: Sealed | undefined = await result(request);
    if (!sealed || !this.key) return undefined;
    try {
      const algorithm = boundTo(name, sealed.iv);
      return new Uint8Array(await crypto.subtle.decrypt(algorithm, this.key, sealed.data));
    } catch {
      return undefined;
    }
  }

  /** Écrit tout ou rien. `undefined` efface. */
  async write(records: Records): Promise<void> {
    await this.change(records, this.key, () => {});
  }

  /** Comme `write`, en effaçant d'abord tout le reste, clé comprise. */
  async replace(records: Records): Promise<void> {
    await this.change(records, undefined, (store) => store.clear());
  }

  private async change(
    records: Records,
    key: CryptoKey | undefined,
    prepare: (store: IDBObjectStore) => void,
  ): Promise<void> {
    if ([...records.values()].some((value) => value)) key ??= await newKey();
    const sealed = new Map<string, Sealed | undefined>();
    for (const [name, value] of records) sealed.set(name, value && (await seal(key!, name, value)));

    await this.transact((store) => {
      prepare(store);
      store.put(this.tab, OWNER);
      if (key) store.put(key, KEY);
      for (const [name, value] of sealed) value ? store.put(value, name) : store.delete(name);
    });
    this.owner = this.tab;
    this.key = key;
  }

  /**
   * Rend la main une fois les données vraiment sur le disque. Un onglet figé, à
   * qui un autre a pris la main, peut se réveiller : il ne doit rien écraser.
   */
  private transact(apply: (store: IDBObjectStore) => void): Promise<void> {
    const transaction = this.database.transaction(STORE, 'readwrite', { durability: 'strict' });
    const store = transaction.objectStore(STORE);
    const owner = store.get(OWNER);
    let replaced = false;
    owner.onsuccess = () => {
      replaced = owner.result !== this.owner;
      if (replaced) transaction.abort();
      else apply(store);
    };
    return new Promise((resolve, reject) => {
      transaction.oncomplete = () => resolve();
      transaction.onabort = () => {
        const reason = replaced ? 'un autre onglet a pris la main' : "l'appareil refuse d'écrire";
        reject(transaction.error ?? new Error(reason));
      };
    });
  }
}

function newKey(): Promise<CryptoKey> {
  return crypto.subtle.generateKey({ name: 'AES-GCM', length: 256 }, false, ['encrypt', 'decrypt']);
}

async function seal(
  key: CryptoKey,
  name: string,
  value: Uint8Array<ArrayBuffer>,
): Promise<Sealed> {
  const iv = crypto.getRandomValues(new Uint8Array(IV_BYTES));
  return { iv, data: await crypto.subtle.encrypt(boundTo(name, iv), key, value) };
}

/** Un enregistrement mis à la place d'un autre ne s'ouvre pas. */
function boundTo(name: string, iv: Uint8Array<ArrayBuffer>): AesGcmParams {
  return { name: 'AES-GCM', iv, additionalData: new TextEncoder().encode(name) };
}

function result<T>(request: IDBRequest<T>): Promise<T> {
  return new Promise((resolve, reject) => {
    request.onsuccess = () => resolve(request.result);
    request.onerror = () => reject(request.error);
  });
}
