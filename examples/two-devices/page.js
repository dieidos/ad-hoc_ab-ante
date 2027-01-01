// What a person sees of the meeting. Every text received is shown as text, never as a page.
import init, { Resumed } from "./pkg/ad_hoc_ab_ante_wasm.js";
import { claim, sweep } from "./keep.mjs";
import { invite, join, relay, resume, TEXT_MAX } from "./meet.js";

const EN = {
  title: "Two devices meet", purpose: "Talk together for an hour.", invite: "Invite somebody", join: "Join with a code",
  code: "Give this code to the other person:", wait: "Waiting for the other device…", type: "The code",
  terms: "What you are asked to accept",
  what: (t) => [`Purpose: ${t.purpose}`, "Two persons, nobody else.", "What each writes goes to the other, and nowhere else.",
    `It ends at ${new Date(t.ends.deadline * 1000).toLocaleTimeString()} at the latest. Either may close it.`,
    "Nothing of what is said is kept. Each may keep their own place on their own device, to come back after a reload."],
  yes: "I accept", no: "No", aloud: "Read these digits aloud to each other. Do not send them in writing.",
  same: "They are the same", other: "They differ", waitYes: "Waiting for the other person's answer…",
  met: "You have met. What you write is sealed for the other device.", write: "Write…", send: "Send", leave: "Leave",
  left: "It is over. Nothing more can be sent.", again: "Start again", failed: "The meeting stopped:",
  others: "This invitation asks for something this page does not know how to show you. Nothing was signed.",
  differ: "The digits differ: somebody may stand between you. Nothing was shared. Start again another way.",
  keep: (h) => `Keep my place on this device until ${h}, in case this page reloads. Not on a shared device.`,
  back: "You have your place again. What was said before is not kept.",
  noRoom: "The meeting is no longer there: the relay stopped, or its time is over. Your place was erased.",
};
const FR = {
  title: "Deux appareils se rencontrent", purpose: "Parler ensemble pendant une heure.", invite: "Inviter quelqu'un",
  join: "Rejoindre avec un code", code: "Donnez ce code à l'autre personne :", wait: "En attente de l'autre appareil…",
  type: "Le code", terms: "Ce qu'on vous propose d'accepter",
  what: (t) => [`But : ${t.purpose}`, "Deux personnes, et personne d'autre.",
    "Ce que chacun écrit va à l'autre, et nulle part ailleurs.",
    `Fin au plus tard à ${new Date(t.ends.deadline * 1000).toLocaleTimeString()}. Chacun peut y mettre fin.`,
    "Rien de ce qui est dit n'est gardé. Chacun peut garder sa place sur son appareil, pour revenir après un rechargement."],
  yes: "J'accepte", no: "Non", aloud: "Lisez-vous ces chiffres à voix haute. Ne les envoyez pas par écrit.",
  same: "Ce sont les mêmes", other: "Ils diffèrent", waitYes: "En attente de la réponse de l'autre personne…",
  met: "Vous vous êtes rencontrés. Ce que vous écrivez est scellé pour l'autre appareil.", write: "Écrire…", send: "Envoyer",
  leave: "Partir", left: "C'est fini. Plus rien ne peut partir.", again: "Recommencer", failed: "La rencontre s'est arrêtée :",
  others: "Cette invitation demande autre chose que ce que cette page sait vous montrer. Rien n'a été signé.",
  differ: "Les chiffres diffèrent : quelqu'un se trouve peut-être entre vous. Rien n'a été partagé. Recommencez autrement.",
  keep: (h) => `Garder ma place sur cet appareil jusqu'à ${h}, si cette page se recharge. Pas sur un appareil partagé.`,
  back: "Vous avez repris votre place. Ce qui s'est dit avant n'est pas gardé.",
  noRoom: "La rencontre n'est plus là : le relais s'est arrêté, ou son temps est passé. Votre place a été effacée.",
};
const { language } = navigator;
const T = language.startsWith("fr") ? FR : EN;
document.documentElement.setAttribute("lang", T === FR ? "fr" : "en");
document.querySelector("h1").textContent = T.title;
const step = document.getElementById("step");

function make(tag, text = "", kind = "") {
  const e = document.createElement(tag);
  e.textContent = text;
  if (kind) e.className = kind;
  return e;
}
const show = (...parts) => step.replaceChildren(...parts);
function button(text, act, kind) {
  const b = make("button", text, kind);
  b.type = "button";
  b.onclick = act;
  return b;
}
/** Shows, and waits for one of two answers. */
const ask = (parts, yes, no) =>
  new Promise((said) => show(...parts, button(yes, () => said(true), "main"), button(no, () => said(false))));

/** The doors this device has opened: written before anybody sees the invitation. */
const person = {
  opened: (print) => localStorage.setItem("opened", `${localStorage.getItem("opened") ?? ""} ${print}`),
  room: (code) => show(make("p", T.code), make("p", code, "big"), make("p", T.wait, "note")),
  accept: (terms) => ask([make("h2", T.terms), ...T.what(terms).map((l) => make("p", l))], T.yes, T.no),
  async same(digits) {
    const same = await ask([make("p", T.aloud), make("p", digits, "big")], T.same, T.other);
    show(make("p", T.waitYes, "note"));
    return same;
  },
};
/** The invitations this device has used: one opens a single meeting, after a reload too. */
const spent = {
  read: () => localStorage.getItem("spent") ?? "",
  add: (print) => localStorage.setItem("spent", `${spent.read()} ${print}`),
};

/** Off until the person asks; absent where the browser cannot protect a key (plain HTTP). */
function keeping(met) {
  if (!navigator.locks || !crypto.subtle) return [];
  const box = make("input");
  box.type = "checkbox";
  box.checked = met.kept();
  box.onchange = () => run(async () => {
    box.disabled = true;
    try {
      if (box.checked) await met.keep(await claim(met.fingerprint, { Resumed }));
      else await met.forget();
    } finally {
      [box.checked, box.disabled] = [met.kept(), false];
    }
  });
  const label = make("label", "", "note");
  label.append(box, ` ${T.keep(new Date(met.until * 1000).toLocaleTimeString())}`);
  return [label];
}

/** The place this device kept, if one still stands and no other tab holds it. */
async function comeBack() {
  if (!navigator.locks || !crypto.subtle || !globalThis.indexedDB) return null;
  for (const name of await sweep()) {
    try {
      const met = await resume(relay(), await claim(name, { Resumed }));
      if (met && !met.holds().closed) return met;
    } catch (e) {
      if (e.message === "NO_ROOM") throw e;
      if (e.message !== "OTHER_TAB") console.warn(e.message);
    }
  }
  return null;
}

async function talk(meeting, first = T.met) {
  const met = await meeting;
  const said = make("div");
  said.id = "said";
  const text = make("input");
  text.maxLength = TEXT_MAX;
  text.placeholder = T.write;
  text.setAttribute("aria-label", T.write);
  const over = () => show(make("p", T.left), button(T.again, () => location.reload(), "main"));
  const send = async () => {
    const content = text.value.trim();
    if (!content) return;
    await met.say(content);
    text.value = "";
    said.append(make("p", content, "mine"));
  };
  text.onkeydown = (e) => { if (e.key === "Enter") run(send); };
  show(make("p", first, "note"), ...keeping(met), said, text, button(T.send, () => run(send), "main"),
    button(T.leave, () => run(async () => { await met.leave(); over(); })));
  for await (const content of met.hear()) said.append(make("p", content));
  over();
}

async function run(act) {
  const error = document.getElementById("error");
  error.textContent = "";
  try {
    await act();
  } catch (e) {
    const known = { NotRecognised: T.differ, OTHER_TERMS: T.others, NO_ROOM: T.noRoom };
    error.textContent = known[e.message] ?? `${T.failed} ${e.message}`;
    if (e.message === "NO_ROOM" || !document.getElementById("said")) show(button(T.again, () => location.reload(), "main"));
  }
}

run(async () => {
  await init();
  const back = await comeBack();
  if (back) return talk(back, T.back);
  const code = make("input");
  code.placeholder = T.type;
  code.setAttribute("aria-label", T.type);
  code.maxLength = 6;
  code.autocapitalize = "characters";
  show(
    button(T.invite, () => run(() => talk(invite(relay(), person, T.purpose))), "main"),
    code,
    button(T.join, () => run(() => talk(join(relay(), person, code.value.trim().toUpperCase(), spent)))),
  );
});
