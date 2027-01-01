// The person's side of a desk. Whatever came from elsewhere is shown escaped, and a yes is a word drawn for it.
import { randomInt } from "node:crypto";

const WORDS = ("amber anchor apple arrow basil beach birch bread brick candle canyon cedar cherry cloud clover cobalt copper coral " +
  "cotton crane daisy delta ember falcon fennel fern flint forest garnet ginger glacier hazel indigo ivory jasmine juniper lagoon lemon " +
  "linen lotus maple marble meadow mint moss nutmeg oak ocean olive onyx opal orchid pebble pepper pine plum poppy quartz raven river " +
  "saffron sage slate thistle tulip velvet violet walnut willow").split(" ");
const REFUSALS_MAX = 3;
const UNSEEN = /[\u2800\p{Cc}\p{Cf}\p{Zl}\p{Zp}\p{Cs}\p{Co}\p{Cn}\p{Default_Ignorable_Code_Point}]|(?! )\p{Zs}/u;

const code = (c) => `<U+${c.codePointAt(0).toString(16).toUpperCase().padStart(4, "0")}>`;
/** A text from elsewhere, as it can be shown: nothing that acts on the terminal, hides, or turns the reading. Its lines are cut
 *  here and marked, so none can pass for a line of the desk. */
export function shown(text, width = 72) {
  const lines = [];
  for (const paragraph of text.split("\n")) {
    let line = "", used = 0;
    for (const c of paragraph) {
      const seen = UNSEEN.test(c) ? code(c) : c;
      const wide = seen.length > 1 ? seen.length : c <= "~" ? 1 : 2;
      if (used + wide > width) {
        lines.push(line);
        line = "", used = 0;
      }
      line += seen, used += wide;
    }
    lines.push(line);
  }
  return lines.map((l) => `  | ${l}`).join("\n");
}

const NARROW = 40; // under this, a request cannot be read

/** `terminal` has `write(text)`, `columns()`, and `ask(columns)`, which throws away what was typed before and gives one line, or
 *  nothing if the window became narrower than `columns`: what it shows was cut for that width. */
export class Person {
  #terminal;
  #turn = Promise.resolve();
  #last = "";
  #refused = new Map();

  constructor(terminal) {
    this.#terminal = terminal;
  }

  /** `foreign`, if any, is shown escaped under the desk's own words. */
  tell(text, foreign) {
    this.#terminal.write(`${text}\n${foreign === undefined ? "" : `${this.#cut(foreign)}\n`}`);
  }

  #columns() {
    return this.#terminal.columns?.() ?? 80;
  }

  /** Four columns for the mark, one left free: a full line would wrap in some terminals. */
  #cut(text, columns = this.#columns()) {
    return shown(text, Math.max(12, Math.min(72, columns - 5)));
  }

  /** `parts`: a string is the desk's own words; `{ of, text }` is a text shown escaped. One request at a time; a no counts for `about`. */
  yes(title, parts, about) {
    const answer = this.#turn.then(async () => {
      if (this.stopped(about)) return false;
      let word, line;
      do {
        const columns = this.#columns();
        if (columns < NARROW) {
          this.tell("This window is too narrow to show you a request: that is a no.");
          return false;
        }
        const last = this.#last;
        do word = WORDS[randomInt(WORDS.length)];
        while (word === last);
        this.#last = word;
        const body = parts.map((p) => (typeof p === "string" ? p : `${p.of}\n${this.#cut(p.text, columns)}`)).join("\n");
        this.#terminal.write(`\n=== ${title}\n${body}\n\nTo say yes, type: ${word}\nAnything else is a no.\n> `);
        line = await this.#terminal.ask(columns);
        if (line === undefined) this.tell("\nThe window became narrower. The same request, shown again:");
      } while (line === undefined);
      const said = line === word;
      if (!said) this.#refused.set(about, (this.#refused.get(about) ?? 0) + 1);
      this.tell(said ? `Yes, ${new Date().toISOString()}.` : "No.");
      if (!said && this.stopped(about)) this.tell(`Three times no: "${about}" is not asked again until this desk is started anew.`);
      return said;
    });
    this.#turn = answer.catch(() => {});
    return answer;
  }

  stopped(about) {
    return (this.#refused.get(about) ?? 0) >= REFUSALS_MAX;
  }
}

/** The real terminal, both ways, or nothing. `ended` is called when the person closes or interrupts it. */
export function realTerminal(ended, input = process.stdin, output = process.stdout) {
  if (!input.isTTY || !output.isTTY) throw new Error("A real terminal is needed: this desk asks a person, and nobody else.");
  input.setRawMode(true);
  input.setEncoding("utf8");
  let line = "", open = null, since = 0, shownFor = 0;
  input.on("data", (chunk) => {
    if (chunk.includes("\u0003")) return ended();
    // Before a question, and in its first instant, what comes was typed for something else.
    if (!open || Date.now() - since < 300 || chunk.startsWith("\u001b")) return;
    for (const c of chunk) {
      if (c === "\r" || c === "\n") {
        const said = line, answer = open;
        line = "", open = null;
        output.write("\n");
        return answer(said);
      }
      if (c === "\u007f" || c === "\b") {
        if (line) output.write("\b \b");
        line = line.slice(0, -1);
      } else if (/[ -~]/.test(c) && line.length < 40) {
        line += c;
        output.write(c);
      }
    }
  });
  input.on("end", ended);
  output.on("resize", () => {
    if (!open || output.columns >= shownFor) return;
    const answer = open;
    line = "", open = null;
    answer(undefined);
  });
  return {
    write: (text) => void output.write(text.replaceAll("\n", "\r\n")),
    columns: () => output.columns || 80,
    ask: (columns) => new Promise((answer) => {
      if ((output.columns || 80) < columns) return answer(undefined);
      line = "", since = Date.now(), open = answer, shownFor = columns;
    }),
  };
}
