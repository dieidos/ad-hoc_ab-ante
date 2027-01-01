# 06 — Amendments

> **State: held** as the procedure of this repository.

> A rule without an amendment procedure is circumvented instead of revised.

---

## Who does what

| Role | Who | What they do |
|---|---|---|
| **Propose** | anybody | bring **the real case** that produced the need. A proposal without a case is a preference |
| **Measure the contract** | whoever guards the architecture of the system that feeds the protocol | say what the change breaks, and only for what they have read |
| **Measure the tightness** | whoever guards security | say what may cross, names included. **Keys, signatures, consent and addresses always go through them, before the code** |
| **Decide** | the owner, or somebody they mandate **explicitly** | one arbitration at a time |
| **Register** | whoever decides | write the motive at the same time as the decision |

- **A relayed mandate is not a received mandate.** It is given where it is exercised.
- **A measurement covers what was read, on the day it was read.** A modified text is measured again.
- **One person holding both measuring roles** gives one look, not two. It is allowed, and it is written.

## The procedure

1. **Name the case**: which gesture, at which consumer, is prevented or distorted.
2. **Measure**, each in their own domain.
3. **Decide, with the motive.** It enters the register of decisions.
4. **Check what it breaks**, below.
5. **Warn the consumers before the push.**

## From *proposed* to *held*

Chapters [`14`](14-meeting.md) to [`17`](17-the-loop.md) began as designs. A design becomes a rule by steps, and the
chapter's state line moves with it:

| Step | What it takes |
|---|---|
| **proposed** | written, with the trials that would prove it wrong |
| **settled** | decided by the owner, after the security review when keys or consent are touched. It has its arbitration |
| **held** | coded on both sides, with vectors, and tried between **two implementations** |

*Settled* without code is written *due*. Nothing is called held because one program agrees with itself.

An idea that fails its trial leaves the chapter, and the register keeps why.

## Versions

- The specification and the crates carry one version, `1.0.0`, **corrected in place** (A76). The anchor is the
  commit.
- **The wire has its own**: `ad-hoc-ab-ante-http/1`, `ab-ante-envelope/1`. Since the messages are read strictly,
  one key more is a new version for whoever is already deployed.
- **Until strangers implement it, the wire may still change under the same number. Afterwards, never.** What
  should enter version 1 enters it before publication ([`17`](17-the-loop.md)).

### What breaks a consumer

| Change | |
|---|---|
| removing or renaming a type, a field, a variant, a gesture | breaks |
| adding a variant to a public enumeration, or a key to a message | breaks |
| refusing what used to be accepted | breaks, even when it is a repair: **writers first, readers after** (A218) |
| changing an arbitration | breaks, even with no effect on the code |
| adding an optional type, a gesture, a trial | does not |
| clarifying a sentence, registering a prefix | does not |

## What belongs to the owner alone

- the licence, the visibility of the repository, and every publication;
- the repository's prohibitions (A30, A31): they protect people who do not sit here;
- adding a prefix to the shared table ([`04`](04-spaces.md)).

## When the specification and a consumer disagree

**The specification decides.** A consumer that cannot hold it proposes an amendment, or declares its departure,
with its motive and its holder. And when the specification and **the code of this repository** disagree, the gap
is written in [`05`](05-conformity.md), under *What the code does not hold yet*, the same day.

> An invariant one breaks without naming it reads later as an oversight, and the first person to fix it will
> break the caution that produced it.
