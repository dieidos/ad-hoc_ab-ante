// Alice and David compare two evaluations. David's file stays with him: only the answer leaves.
// The twelve words, both sides in this one program. Build the module first: `python packages/build.py`.
import { existsSync } from "node:fs";

if (!existsSync(new URL("../packages/link/node/ad_hoc_ab_ante.wasm", import.meta.url))) {
  console.error("Build the module first, with Rust: `python packages/build.py`. What it needs: packages/link/node/README.md");
  process.exit(1);
}
const { connect, listen, terms } = await import("../packages/link/node/index.js");

// A script stands in for two people who read their six digits to each other. Between real people, by voice.
const read = [];
const confirm = (digits) => new Promise((said) => {
  read.push({ digits, said });
  if (read.length < 2) return;
  const same = read[0].digits === read[1].digits;
  console.log(`\n2. Each side shows six digits: ${read[0].digits} and ${read[1].digits}. ${same ? "The same: the link opens." : "Different: nobody goes on."}`);
  console.log("   (Here a script compares them. Between two people, compare them by voice, never by program.)");
  for (const side of read) side.said(same);
});

let alice, david;
const later = (give) => (text) => queueMicrotask(() => give(text)); // your road goes here: a WebSocket, a queue, a file

const davidsScore = 82;
david = listen({ terms: ["compare"], purpose: "Compare two evaluations", lasts: 3600, send: later((t) => alice.receive(t)), confirm });
david.subscribe("compare", (score) => (score === davidsScore ? "same score" : "let's talk"), { answers: true });

console.log("1. David invites Alice. Before she says yes, she reads the agreement:\n");
for (const line of terms(david.invite).says) console.log(`   ${line}`);
alice = connect(david.invite, { send: later((t) => david.receive(t)), confirm });

const answer = await alice.call("compare", 82);
console.log(`\n3. Alice sends 82, and runs the function David prepared. It answers: "${answer}". His file stayed with him.`);

let refusal;
try {
  alice.publish("file", "the whole file");
} catch (e) {
  refusal = e.reason;
}
console.log(`\n4. Alice tries to send on "file", which is not in the agreement: refused (${refusal}).`);

alice.close();
await new Promise((done) => setTimeout(done, 20));
console.log(`\n5. Alice leaves. At David's, the link is ${david.state}: nothing passes any more, either way.`);

if (answer !== "same score" || refusal !== "UnknownTopic" || david.state !== "closed") {
  console.error("\nFAIL");
  process.exit(1);
}
console.log("\nPASS");
