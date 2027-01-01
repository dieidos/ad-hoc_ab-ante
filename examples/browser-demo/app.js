// The demonstration's page: it calls the crate (`ad-hoc-ab-ante-wasm`, built into `pkg/` by
// `python packages/build.py --browser examples/browser-demo/pkg`) and shows what it answers. It reads the
// clock and passes it in: the crate never reads one. It opens no connection.

import init, { Demo } from "./pkg/ad_hoc_ab_ante_wasm.js";

const $ = (id) => document.getElementById(id);
// The crate's time is a u64: it crosses into JavaScript as a BigInt.
const now = () => BigInt(Math.floor(Date.now() / 1000));

function show(answer) {
  const a = JSON.parse(answer);
  const wire = $("wire");
  const line = document.createElement("div");
  line.className = `event ${a.half ?? ""}`;
  const head = document.createElement("div");
  head.className = "head";
  head.textContent = a.refused && !a.did
    ? `refused — ${a.refused}`
    : `${a.click ? `click ${a.click} · ` : ""}${a.who ?? ""} · ${a.did ?? ""}`;
  line.appendChild(head);
  if (a.refused && a.did) {
    const r = document.createElement("div");
    r.className = "refused";
    r.textContent = a.refused;
    line.appendChild(r);
  }
  for (const w of a.wire ?? []) {
    const d = document.createElement("div");
    d.textContent = `${w.half} · ${w.kind} · ${w.direction} · ${w.verified ? "signature verified" : "UNSIGNED"}\n` +
      `webhook-id: ${w.webhook_id}\nwebhook-signature: ${w.signature}\n${w.body}`;
    d.style.whiteSpace = "pre-wrap";
    line.appendChild(d);
  }
  if (!(a.wire ?? []).length && a.click) {
    const d = document.createElement("div");
    d.textContent = "nothing crosses";
    line.appendChild(d);
  }
  wire.prepend(line);
  return a;
}

function enable(...ids) {
  for (const id of ids) $(id).disabled = false;
}

function disable(id) {
  $(id).disabled = true;
}

await init();
const demo = new Demo(Math.floor(Math.random() * 2 ** 32));

$("b1").onclick = () => {
  show(demo.write("The deadline is Friday"));
  $("u1").textContent = "Wrote: « The deadline is Friday » — in their own journal.";
  disable("b1");
  enable("b2");
};
$("b2").onclick = () => {
  show(demo.publish(now()));
  disable("b2");
  enable("b3");
};
$("b3").onclick = () => {
  show(demo.look(now()));
  disable("b3");
  enable("b4");
};
$("b4").onclick = () => {
  show(demo.ask(now()));
  $("u2").textContent = "Asked User 1: yes or no, within 60 s.";
  disable("b4");
  enable("b5");
};
$("b5").onclick = () => {
  show(demo.reply(now()));
  $("u1").textContent = "Replied: yes.";
  disable("b5");
  enable("b6");
};
$("b6").onclick = () => {
  show(demo.decide("The deadline is Monday", now()));
  $("u2").textContent = "Decided: « The deadline is Monday ».";
  disable("b6");
  enable("b7");
};
$("b7").onclick = () => {
  const a = show(demo.see_both());
  const both = $("both");
  both.textContent = "";
  for (const p of a.side_by_side) {
    const pair = document.createElement("div");
    pair.className = "pair";
    for (const [who, text] of [["mine", p.mine], [p.theirs_author, p.theirs]]) {
      const d = document.createElement("div");
      d.textContent = `${who}: ${text}`;
      pair.appendChild(d);
    }
    both.appendChild(pair);
  }
  disable("b7");
  enable("b8");
};
$("b8").onclick = () => {
  show(demo.withdraw(now()));
  $("u2").textContent = "Withdrew — by adding an entry.";
  disable("b8");
};

setInterval(() => {
  const a = JSON.parse(demo.lapse(now()));
  if (a.lapsed) show(JSON.stringify({ ...a, half: "ab_ante", who: "the expiry" }));
}, 1000);
