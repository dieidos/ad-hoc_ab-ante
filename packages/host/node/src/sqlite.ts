// A store in one file, for `host.ts`. Apart from it, because `node:sqlite` needs Node 22.13 or newer, and warns that it may
// still change. What the file holds survives a stop, and with it the tickets. What is erased is overwritten in it. Make the
// file's folder readable by its owner alone: this does not do it.

import { DatabaseSync } from "node:sqlite";
import { Unavailable, type Kept, type Store } from "./index.ts";

export class SqliteStore implements Store, Kept {
  readonly #db: DatabaseSync;
  #depth = 0;

  /** @param waitMs how long to wait for another program that writes in the file. Everything waits meanwhile. */
  constructor(path: string, { waitMs = 1_000 }: { waitMs?: number } = {}) {
    this.#db = new DatabaseSync(path);
    this.#db.exec(`PRAGMA busy_timeout = ${Math.trunc(waitMs)}`);
    this.#db.exec("PRAGMA secure_delete = ON");
    this.#db.exec("CREATE TABLE IF NOT EXISTS kept (t TEXT, k TEXT, v TEXT NOT NULL, PRIMARY KEY (t, k))");
  }

  close(): void {
    this.#db.close();
  }

  open<T>(work: (kept: Kept) => T): T {
    const inner = this.#depth > 0;
    try {
      this.#db.exec(inner ? "SAVEPOINT inner_work" : "BEGIN IMMEDIATE");
      this.#depth += 1;
      try {
        const given = work(this);
        this.#db.exec(inner ? "RELEASE inner_work" : "COMMIT");
        return given;
      } catch (e) {
        // A refused COMMIT leaves the transaction open: it is undone like any other failure.
        this.#undo(inner);
        throw e;
      } finally {
        this.#depth -= 1;
      }
    } catch (e) {
      if ((e as { code?: unknown } | null)?.code === "ERR_SQLITE_ERROR") throw new Unavailable("the store did not answer", { cause: e });
      throw e;
    }
  }

  #undo(inner: boolean): void {
    try {
      this.#db.exec(inner ? "ROLLBACK TO inner_work; RELEASE inner_work" : "ROLLBACK");
    } catch {
      // Some failures end the transaction by themselves: nothing is left to undo.
    }
  }

  get<T>(table: string, key: string): T | null {
    const found = this.#db.prepare("SELECT v FROM kept WHERE t = ? AND k = ?").get(table, key);
    return found === undefined ? null : (JSON.parse(found["v"] as string) as T);
  }

  put(table: string, key: string, value: unknown): void {
    this.#db.prepare("INSERT OR REPLACE INTO kept VALUES (?, ?, ?)").run(table, key, JSON.stringify(value));
  }

  drop(table: string, key: string): void {
    this.#db.prepare("DELETE FROM kept WHERE t = ? AND k = ?").run(table, key);
  }

  all<T>(table: string, start = ""): [string, T][] {
    const rows = this.#db.prepare("SELECT k, v FROM kept WHERE t = ? AND k >= ? AND k < ? ORDER BY k").all(table, start, `${start}\u{10ffff}`);
    return rows.map((row) => [row["k"] as string, JSON.parse(row["v"] as string) as T]);
  }
}
