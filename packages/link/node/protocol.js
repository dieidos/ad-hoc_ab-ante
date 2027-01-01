// The whole protocol, for who needs more than `listen` and `connect`: several members, precise terms, a place kept.
//
// The rules and the keys live in one WebAssembly file, the same Rust code as in the browser. This module gives it the hour and the
// random bytes, and nothing else: it opens no connection and writes no file. Carrying the texts is your program's part.
//
// Every refusal throws `Refused`, whose `reason` is the protocol's. Hours are whole seconds; `now` is this computer's clock unless given.
import { ask, hex, randomBytes, Refused, stopped } from "./module.js";

export { Broken, Refused } from "./module.js";

const clock = () => Math.floor(Date.now() / 1000);
const GIVEN = Symbol("given by the module");
const gone = new FinalizationRegistry((at) => stopped() || ask("drop", at));

/** Something the module holds, keys included. `forget()` zeroes it now. */
class Held {
  #at;
  constructor(at) {
    this.#at = at;
    gone.register(this, at, this);
  }
  /** The number of this object; asked with `true`, it leaves it. */
  _on(leaves = false) {
    const at = this.#at;
    if (at === undefined) throw new Refused("Closed");
    if (leaves) {
      this.#at = undefined;
      gone.unregister(this);
    }
    return at;
  }
  forget() {
    if (this.#at !== undefined) ask("drop", this._on(true));
  }
  toJSON() {
    throw new TypeError("keys do not leave the module");
  }
}

const made = (what, mark, given) => {
  if (mark !== GIVEN) throw new TypeError(`${what} is given by another object`);
  return given;
};

/** The zone as this device judges it: from the signatures it received, never from the host's word. */
export class View extends Held {
  constructor(terms, own) {
    super(terms === GIVEN ? own : ask("ZoneView", undefined, terms, own));
  }
  static restored(state) {
    return new View(GIVEN, ask("ZoneView.restored", undefined, state));
  }
  state() {
    return ask("ZoneView.state", this._on());
  }
  /** Takes in a revision of the terms. */
  learn(terms, now = clock()) {
    ask("ZoneView.learn", this._on(), terms, now);
  }
  /** Takes in a signed gesture. False: it was known. */
  receive(gesture, now = clock()) {
    return ask("ZoneView.receive", this._on(), gesture, now);
  }
  widens(terms) {
    return ask("ZoneView.widens", this._on(), terms);
  }
  regained(terms, role) {
    return ask("ZoneView.regained", this._on(), terms, role);
  }
  /** What stands at this hour. */
  holds(now = clock()) {
    return JSON.parse(ask("ZoneView.holds", this._on(), now));
  }
  /** Throws `Refused` when this message is not allowed. Ask it before using a message. */
  allowed(sender, message, recipients, { answered, now = clock() } = {}) {
    ask("ZoneView.allowed", this._on(), sender, message, answered, recipients, now);
  }
}

/** What a host at its door and a member both do. */
class Hand extends Held {
  /** Seals a gesture, terms or a message for one member. */
  sealTo(view, to, text, deadline, { answered, now = clock() } = {}) {
    return ask("seal_to", this._on(), view._on(), to, text, answered, deadline, now, randomBytes(56));
  }
  /** Opens what one member sealed, once. Ask `view.allowed` before using a message. */
  openFrom(view, sender, envelope, now = clock()) {
    return ask("open_from", this._on(), view._on(), sender, envelope, now);
  }
  renew(terms, rights, until, now = clock()) {
    return ask("renew", this._on(), terms, rights, until, now);
  }
  /** Gives up every right but those listed; none listed leaves the zone. Gives the signed gesture, to send. */
  withdraw(terms, rights = "", now = clock()) {
    return ask("withdraw", this._on(), terms, rights, now);
  }
  /** Says that the zone may close. Gives the signed gesture, to send. */
  close(terms, now = clock()) {
    return ask("close", this._on(), terms, now);
  }
  askReturn(connection, now = clock()) {
    return ask("ask_return", this._on(), connection, now, randomBytes(32));
  }
  cameBack(view, answer, now = clock()) {
    return JSON.parse(ask("came_back", this._on(), view._on(), answer, now));
  }
}

/** One side of a zone of two, after the meeting. */
export class Member extends Hand {
  constructor(mark, at) {
    super(made("Member", mark, at));
  }
  key() {
    return ask("Member.key", this._on());
  }
  /** Seals a text for the other side. */
  seal(text, deadline) {
    return ask("Member.seal", this._on(), text, deadline, randomBytes(56));
  }
  /** Opens what the other side sealed, once. */
  open(envelope, now = clock()) {
    return ask("Member.open", this._on(), envelope, now);
  }
  /** Opens what the other side sealed, when its text carries a number that only grows. **Check that number yourself**: the same
   *  envelope opens again here. */
  hear(envelope, now = clock()) {
    return ask("Member.hear", this._on(), envelope, now);
  }
  /** The sealed text to store so that this place can be taken again, only if the person asked. `wrap`: 32 secret bytes,
   *  another each time. Finish storing before you send what was signed. */
  keep(view, wrap, count, { beside = "", now = clock() } = {}) {
    return ask("Member.keep", this._on(), view._on(), wrap, count, beside, now, randomBytes(24));
  }
  /** `connection`: `connectionOf` the ticket this device uses, never a value that came with the question. */
  comeBack(view, question, connection, now = clock()) {
    return ask("Member.come_back", this._on(), view._on(), question, connection, now);
  }
}

/** The invited side of a meeting. Whoever it speaks for has read the terms and said yes. `nature`: `person` only for a person. */
export class Guest extends Held {
  constructor(invitation, role, until, { nature = "program", actsFor, spent = "", now = clock() } = {}) {
    super(ask("MeetingGuest", undefined, invitation, spent, role, nature, actsFor, until, now, randomBytes(152)));
  }
  /** The first step, to send. */
  first() {
    return ask("MeetingGuest.first", this._on());
  }
  /** Reads a step of the host. `next` is `spend` (store `spent`, then send `envelope`), `compare` (show `digits`) or `seated`. */
  receive(envelope, { spent = "", now = clock() } = {}) {
    return JSON.parse(ask("MeetingGuest.receive", this._on(), envelope, spent, now, randomBytes(56)));
  }
  /** The person's answer to the six digits. Gives the step to send. */
  confirm(same) {
    return ask("MeetingGuest.confirm", this._on(), same, randomBytes(56));
  }
  /** The member this guest became. This object ends here. */
  member() {
    return new Member(GIVEN, ask("MeetingGuest.member", this._on(true)));
  }
}

/** The side that invites. Its keys come first, for the terms name them; then the door, with the invitation. */
export class Host extends Hand {
  constructor(zone = hex(randomBytes(16))) {
    super(ask("MeetingHost", undefined, zone, randomBytes(64)));
    this.zone = zone;
  }
  key() {
    return ask("MeetingHost.key", this._on());
  }
  exchange() {
    return ask("MeetingHost.exchange", this._on());
  }
  /** Accepts its own terms and opens the door. */
  open(invitation, until, { nature = "program", now = clock() } = {}) {
    return ask("MeetingHost.open", this._on(), invitation, nature, until, now);
  }
  /** Reads a guest's first step. */
  arrive(envelope, now = clock()) {
    return JSON.parse(ask("MeetingHost.arrive", this._on(), envelope, now, randomBytes(88)));
  }
  /** Reads a later step. `next` is `compare` (send `envelope`, show `digits`) or `confirmed`. */
  receive(envelope, now = clock()) {
    return JSON.parse(ask("MeetingHost.receive", this._on(), envelope, now, randomBytes(56)));
  }
  /** This side's person answers to the six digits: always asked. */
  confirm(guest, same) {
    ask("MeetingHost.confirm", this._on(), guest, same);
  }
  /** Gives the seat, once both said yes. */
  seat(guest, { ticket, secret, now = clock() } = {}) {
    return JSON.parse(ask("MeetingHost.seat", this._on(), guest, ticket, secret, now, randomBytes(56)));
  }
  /** This host towards the guest it seated, in a zone of two. The door closes, and this object ends. */
  member(accept) {
    return new Member(GIVEN, ask("MeetingHost.member", this._on(true), accept));
  }
}

/** A place taken again, from what `Member.keep` gave. `seen`: the last count this device remembers. */
export class Resumed extends Held {
  constructor(kept, wrap, seen, now = clock()) {
    super(ask("Resumed", undefined, kept, wrap, seen, now));
  }
  /** The member, once. */
  member() {
    const at = ask("Resumed.member", this._on());
    return at === null ? null : new Member(GIVEN, at);
  }
  /** Its view, once. */
  view() {
    const at = ask("Resumed.view", this._on());
    return at === null ? null : new View(GIVEN, at);
  }
  beside() {
    return ask("Resumed.beside", this._on());
  }
  count() {
    return ask("Resumed.count", this._on());
  }
}

/** One attachment's secret, for signing and checking HTTP calls. It never comes out. */
export class Signer extends Held {
  constructor(secretText) {
    super(ask("Signer", undefined, secretText));
  }
  sign(id, timestamp, body) {
    return ask("Signer.sign", this._on(), id, timestamp, body);
  }
  verify(id, timestamp, signatures, body, now = clock()) {
    ask("Signer.verify", this._on(), id, timestamp, signatures, body, now);
  }
}

const bytes = (text) => Uint8Array.from(text.match(/../g) ?? [], (two) => parseInt(two, 16));

/** What a person must see before their yes. Null: the terms are read elsewhere. */
export const invitationTerms = (invitation) => ask("invitation_terms", undefined, invitation);
export const agreementFingerprint = (terms) => ask("agreement_fingerprint", undefined, terms);
/** Whether `next` cites `former`, and `former` allowed it. It proves nothing about who invites. */
export const agreementCites = (next, former) => ask("agreement_cites", undefined, next, former);
export const connectionOf = (ticket) => ask("connection_of", undefined, ticket);
export const signingPublic = (seed) => bytes(ask("signing_public", undefined, seed));
export const exchangePublic = (secret) => bytes(ask("exchange_public", undefined, secret));
/** Seals bytes for a device whose key is known, outside any meeting. */
export const sealEnvelope = (matter, recipient, deadline, lapse, recipientPublic, senderSeed) =>
  ask("seal", undefined, matter, recipient, deadline, lapse, recipientPublic, senderSeed, randomBytes(32), randomBytes(24));
/** `sender` comes from the meeting or the agreement, never from the envelope. */
export const openEnvelope = (wire, recipientSecret, sender, recipient, now = clock()) =>
  bytes(ask("open", undefined, wire, recipientSecret, sender, recipient, now));
/** Whether the signature holds: what a relay checks, opening nothing. */
export const verifyEnvelope = (wire) => void ask("verify", undefined, wire);
