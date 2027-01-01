// One place kept on one device, so that a page loaded anew takes it again (spec/16). Nothing is kept unless the person asked:
// call `claim` only after that yes. ⛔ Never on a shared device.
//
// ⚠️ What this does not protect from: a script in this page can use the key and open everything. The derived bytes are in the
// page for an instant, and a page cannot promise that they are gone. A whole store put back as it was is not seen here.
// Nothing is imported: `claim` is given the module's `Resumed`, so a page loads the module its own way.

const LABEL = new TextEncoder().encode("ad-hoc-ab-ante keep v1\n");
const now = () => BigInt(Math.floor(Date.now() / 1000));

/** The device's store. `read(name)` gives `{key, salt, text, count}` or nothing, and `names()` every name held.
 *  `write(name, place, count)` replaces it **only if the
 *  count held is `count`** (0: nothing is held), looked at inside the same transaction, or throws `READ_FIRST`. `erase(name)` takes the
 *  key and the rest at once: they are one record. Each promise ends when the writing has ended, not when it was asked. */
export function indexedStore(indexedDB = globalThis.indexedDB, base = "ad-hoc-ab-ante-place") {
  const opened = new Promise((done, fail) => {
    const asked = indexedDB.open(base, 1);
    asked.onupgradeneeded = () => asked.result.createObjectStore("place");
    asked.onsuccess = () => done(asked.result);
    asked.onerror = () => fail(asked.error);
    asked.onblocked = () => fail(new Error("BLOCKED"));
  });
  const run = async (mode, act) => {
    const db = await opened;
    return new Promise((done, fail) => {
      const t = db.transaction("place", mode, { durability: "strict" });
      let why;
      const got = act(t.objectStore("place"), (reason) => { why = new Error(reason); t.abort(); });
      t.oncomplete = () => done(got?.result);
      t.onabort = () => fail(why ?? t.error ?? new Error("NOT_STORED"));
    });
  };
  return {
    names: () => run("readonly", (s) => s.getAllKeys()),
    read: (name) => run("readonly", (s) => s.get(name)),
    write: (name, place, count) => run("readwrite", (s, stop) => {
      const held = s.get(name);
      held.onsuccess = () => ((held.result?.count ?? 0n) === count ? s.put(place, name) : stop("READ_FIRST"));
    }),
    erase: (name) => run("readwrite", (s) => { s.delete(name); }),
  };
}

/** ⛔ Called **as soon as the page opens**, whether or not somebody comes back: nothing erases a place by itself, and one whose time is
 *  over stays on the disk until a page looks. Gives the names that remain. */
export async function sweep(store = indexedStore()) {
  const alive = [];
  for (const name of await store.names()) {
    const place = await store.read(name);
    let until = 0;
    try { until = JSON.parse(place.text).until; } catch { /* what cannot be read is over */ }
    if (until > Number(now())) alive.push(name);
    else await store.erase(name);
  }
  return alive;
}

/** Takes the place `name` for this tab alone. Throws `NOT_SECURE` where the browser has no locks or no keys (plain http), and
 *  `OTHER_TAB` when another tab holds it: the page then offers no keeping. */
export async function claim(name, { Resumed, store, locks = globalThis.navigator?.locks, crypto = globalThis.crypto } = {}) {
  if (typeof Resumed !== "function") throw new Error("NO_MODULE"); // here, and not in `load`, which would erase the place
  if (!locks || !crypto?.subtle) throw new Error("NOT_SECURE");
  store ??= indexedStore();
  const lock = `ad-hoc-ab-ante-place ${name}`;
  let free = null;
  let key, member; // the sealing key, and the one member this page may store
  let seen = 0n; // the last count this page wrote or read
  let erased = false; // a new yes takes a new `claim`
  let asleep = false; // the lock was let go: another tab may have gone further
  let turn = Promise.resolve();

  const take = () => new Promise((done, fail) => {
    let own;
    locks.request(lock, { mode: "exclusive", ifAvailable: true }, (held) => {
      if (!held) return fail(new Error("OTHER_TAB"));
      return new Promise((release) => { free = own = release; done(); });
    }).catch(fail).finally(() => {
      if (own && free === own) [free, asleep] = [null, true]; // the browser took it away
    });
  });
  const mine = () => { if (!free) throw new Error("NOT_HELD"); };
  /** One thing at a time: two storings that cross would leave the older one. */
  const alone = (act) => {
    const next = turn.then(() => { mine(); return act(); });
    turn = next.catch(() => {});
    return next;
  };
  const erase = async () => { erased = true; await store.erase(name); };
  const wrap = async (salt) => {
    const said = new Uint8Array(LABEL.length + salt.length);
    said.set(LABEL);
    said.set(salt, LABEL.length);
    return new Uint8Array(await crypto.subtle.sign("HMAC", key, said));
  };
  await take();

  return {
    /** ⛔ Await it **before** sending what was signed or using what was opened. When it throws, nothing leaves. It throws `READ_FIRST` when
     *  something newer, or something never read here, is held; and `OTHER_MEMBER` for a member that `load` has replaced. */
    save: (from, view, beside) => alone(async () => {
      if (erased) throw new Error("ERASED");
      if (asleep) throw new Error("READ_FIRST");
      if (member && member !== from) throw new Error("OTHER_MEMBER");
      key ??= await crypto.subtle.generateKey({ name: "HMAC", hash: "SHA-256" }, false, ["sign"]);
      const salt = crypto.getRandomValues(new Uint8Array(32));
      const count = seen + 1n;
      const text = from.keep(view, await wrap(salt), count, beside, now(), crypto.getRandomValues(new Uint8Array(24)));
      await store.write(name, { key, salt, text, count }, seen);
      [seen, member] = [count, from];
    }),
    /** What was kept: `{member, view, beside}`, or `null`. From there **only this member is stored**: the one held before is over.
     *  Whatever cannot be taken again is erased, and the reason thrown. A text older than this page's own is refused and **left there**:
     *  this page stops, and a new `claim` may read it. */
    load: () => alone(async () => {
      const kept = await store.read(name);
      if (!kept) {
        if (seen > 0n) erased = true; // another tab ended it
        asleep = false;
        return null;
      }
      try {
        key = kept.key;
        const place = new Resumed(kept.text, await wrap(kept.salt), seen, now());
        const back = { member: place.member(), view: place.view(), beside: place.beside() };
        [seen, member, asleep] = [place.count(), back.member, false];
        return back;
      } catch (why) {
        // An older count may be a new yes, given in another tab after an erasing: it is not this page's to erase.
        if (why.message === 'Malformed("count")') erased = true;
        else await erase();
        throw why;
      }
    }),
    /** On leaving, at the end of the zone, at the deadline, or when the person changes their mind. **A departure does not wait
     *  for it**: if it fails, the departure leaves all the same, and the page tries again. */
    erase: () => alone(erase),
    /** Gives the place up to another tab. After that, nothing here acts. */
    release: async () => { await turn; free?.(); free = null; asleep = true; },
    /** The page wakes up: the lock taken again. `save` then refuses until `load`. */
    wake: async () => { if (!free) await take(); },
  };
}
