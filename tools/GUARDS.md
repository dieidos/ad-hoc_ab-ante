# How this repository watches itself

This file is for whoever **changes this repository**. It binds no implementation of the protocol: what a
consumer must prove is in [`spec/05`](../spec/05-conformity.md). It was part of that chapter until A220.

The requirement numbers are shared by the two files, without a gap and without a repeat.

> A rule stated without a guard comes back by the same road.

---

## What the repository tries

| # | Property | Trial |
|---|---|---|
| **C25** | **Empty is not clean** | a guard can bite perfectly on a planted fault **and read nothing of the repository**. The witness arm blinds it and requires a refusal (A85) |
| **C26** | **The tree is as `rustfmt` would write it** | `cargo fmt --all --check`, its own step. The convention held **by habit** and gave way at the thirty-eighth commit; and the CI **installed** `rustfmt` without ever calling it (A104) |
| **C27** | **The surface guard is tried too** | `check-guards.sh` tried **only one in two**. The most elaborate one in the repository was the only one nobody replayed (A112) |
| **C28** | **The CI holds what it promises** | strict mode declared, **one single** trigger, **no copied floor** — checked by the chain, because a CI that runs only on request cannot guard itself (A113) |
| **C29** | **Every guard has its witness arm** | the arm enumerates `tools/check-*` and **refuses** a guard not appearing there. *What repeats four times is not a series of oversights: it is a class one has not closed* (A114) |
| **C30** | **A written count concords with what it counts** | the corpus announces a number of steps; the guard **confronts it with the measurement**. *A number written beside what it counts goes stale in silence, and fixing it merely restarts the counter* (A116) |
| **C31** | **Trait members are named** | they are **public without carrying the word `pub`** — and that is where **what a consumer writes** lives. A guard looking for the word never sees them (A119) |
| **C32** | **A witness arm without its guard is refused** | every `tools/check-*` path named in the arm must **exist**. Otherwise the arm credits a refusal to what refused nothing: *an arm concluding from its guard's redness does not tell the bite from the absence* (A121) |
| **C36** | **The family count concords with the file** | the guard counts the prefixes of `vectors.txt`, `input.` removed. *Two counts under a single word make two truths* (A127) |
| **C37** | **The compile-refusal count is confronted with the folder** | each harness carries its `EXPECTED`. *The glob counts what it finds; it compares it with nothing* — and it passed **green on zero files** (A130) |
| **C38** | **No success line carries a written number** | steps, patterns, canaries and guards are **counted**. *One checks what turns red; one reads what turns green* (A131) |
| **C39** | **The non-vacuity rule is placed where one applies it** | opening section of this document, with its four bites and its three shapes. *Repetition is not position* (A132) |
| **C40** | **Every guard cries when its input is removed** | measured, never inferred. ➕ a **floor** of trials, because `cargo test` returns green on zero trials (A133) |
| **C42** | **Every guard has an arm AND a caller** | *a tried guard that nothing runs is as mute as an absent guard, with the added appearance of being held* (A136) |
| **C43** | **The whole chain runs somewhere other than here** | **18** steps on a fresh runner at the last pass, floors **read**, strict mode — ⚠️ a **historical** count, not today's. *An absent guardian does not suspend drift: it makes it invisible* (A137) |
| **C44** | **The count of `D` obligations concords** | third instance of the class of written counts, after the steps and the families (A139) |
| **C46** | **The counts that grow are guarded** | acts of the demonstrator and compile refusals. *What enters here is what grows in silence — a guard one fills with ceremony stops being read* (A141) |
| **C47** | **Read access is written, and the `git` route tried** | `09-access.md` says that reading needs no identity, and how to pin; the chain **fetches the crate through the repository** instead of asserting it (A142) |
| **C48** | **Every declared pattern searches somewhere** | *a guard proving it knows how to search does not prove it has searched* (A85, A143) |
| **C49** | **No fingerprint written in a manual** | they show the **shape**, never the value. *A number one does not write cannot go stale* — and the register, for its part, is history (A146) |
| **C50** | **A guard names what it saw** | biting and releasing is not enough: *a guard turning red for the right reason under the wrong name sends one looking in the wrong place* (A147) |
| **C51** | **Every input of the guard is declared, and its absence named** | *crashing and refusing return the same exit code, and only the second says what to do* — and *a list one can forget to keep holds nothing* (A148) |
| **C52** | **The shell guards name their input too** | *a tool error preceding a refusal makes it illegible: the reader believes the guard crashed, when it bit* (A149) |
| **C53** | **A step that turns red says what it saw** | the chain returned `FAILED` and **nothing else**: everything went to `/dev/null`. *A tool that speaks at every gesture stops being read* — so it speaks **only when turning red** (A150) |
| **C54** | **And it names the FAULT, not merely the object** | three steps named the crate, the bindings, or nothing. *Naming the object without naming the fault leaves one searching the whole object* (A151) |
| **C55** | **The three counts of `07` concord** | rows, locks, hands — *a right measurement reassures about the instant and does not guard the morrow* (A139, A153) |
| **C56** | **Every concordance clause proves that it read** | *an instrument that finds nothing and an empty object return the same count* — and *what one holds by imitation, the next person does not imitate* (A154) |
| **C57** | **Every cross-reference to an arbitration leads somewhere** | and the extractor guards itself by **contiguity**, not by witnesses: *one witness per shape guards known shapes; it does not guard against ignorance of a shape* (A155) |
| **C58** | **Public fields are surface, and the residue guards unknown shapes** | *the surface is not what carries a keyword: it is what one can reach* — and *patterns say what one thought to look for; the residue says what one did not think of* (A156) |
| **C59** | **The names a guard uses exist, including on branches never taken** | *a guard is played, in normal running, only on its silent path: its faults live exactly where nobody looks — in what it would say if it had to speak* (A157) |
| **C60** | **Rule ⑩ is MEASURED, no longer merely stated** | *a stated rule is the best place to hide its own breach: the reader who has just read it believes it held* (A159) |
| **C61** | **The names guard knows HOW MUCH it looked at** | *a guard that does not know how much it looked at does not know whether it looked* — its hand-written walk compares itself with `ast.walk`, exhaustive and sharing not one line with it (A160) |
| **C62** | **Every guard is tried on the void, or exempted IN WRITING** | and the summary names **the fault that occurred**, not the usual one: *whoever reads only the last line goes looking in the wrong place* (A161) |
| **C63** | **Every declared pattern is tried, and the closure sees it whatever its name** | *an equality asserted between a counter and itself is never verified: it merely is the same thing written twice* (A162) |
| **C64** | **A requirement missing from BOTH tables at once is seen** | *two wrong counts of the same amount agree as well as two right ones* — the **contiguity** of the sequence and the **residue bounded to the table**, each with its limit written (A163) |
| **C65** | **Every biting arm proves the REASON of the refusal, not merely the redness** | *an arm requiring only that the guard turn red is green as soon as it turns red, for any reason at all* (A164) |
| **C66** | **A guard's arm and its caller are PROGRAM, not prose** | *a closure asking "is this name mentioned" is weaker than one asking "is this name a member"* (A165) |
| **C67** | **Every public item is PLAYED by at least one trial, not merely NAMED** | *an item named but never played gives the consumer a sentence where it needs a gesture* (A166) |
| **C68** | **The whole chain leaves the repository as it found it** | *a standard the trial rewrites no longer measures the trial: it copies it* (A167) |
| **C69** | **The CI workflow RUNS the chain, and does not merely describe it** | *a contract describing how the thing would be done does not oblige anyone to do it* (A169) |
| **C70** | **Every manifest DETACHED from the workspace is run and carries its floor** | *the workspace's floor does not cover what is detached from the workspace — and what one detaches is precisely what proves the most* (A170) |
| **C71** | **A missing tool is NAMED; it neither crashes nor lies** | *a presence probe answers "does this name exist"; only a functional probe answers "does it work"* (A172) |
| **C72** | **The token's expiry: an impossible date is named, an expired token is not called "near"** | *a shape pattern says how a thing is written, never whether it exists* (A174) |
| **C75** | **The README diagram names only what exists, and its calls are real** | *two faults in four questions: without a guard, a drawing drifts* (A178) |
| **C78** | **A table that declares itself the surface names only what the code carries** | *a guard reading the code towards the prose lets the prose age in the other direction* (A185) |
| **C79** | **A declared pattern is wired by a CALL, and each layer has its witness arm** | *a rename moves what a name looks like, never what it means* (A186) |
| **C80** | **The root holds the eight decided folders, and each says what it is for** | *a repository gathers folders one by one, each for a good reason, until nobody finds the way* (A228) |

---

## ⛳ What a guard must hold — **the list, gathered**

**To be read before writing a guard. It is the only page that carries them all.**

These requirements were discovered **one by one, on different objects**, and each lived in the
arbitration that produced it — dated, buried, unfindable for whoever writes the next one.

> *A rule repeated ten times at the leaves is not a rule placed: repetition is not position* (A132) —
> and *what one holds by imitation, the next person does not imitate* (A154).

| # | A guard must… | Born of |
|---|---|---|
| **①** | **know how to search** — its patterns find **witnesses** known to be present, or it declares itself in default. ⚠️ **Measured for the names guard alone** (A160); elsewhere, still held by hand | A85, A160 |
| **②** | **have searched** — **canaries** prove it read the repository, and not merely that it would know how to | A85, A112 |
| **③** | **bite AND release** — a witness arm plants the fault, then removes it | A82 |
| **④** | **exist in both directions** — every guard has **an arm** (A114) *and* **a caller** (A136); every declared pattern **searches somewhere** (A143) | A114, A136, A143 |
| **⑤** | **name what it saw** — not merely turn red: turn red **under the right name** | A147 |
| **⑥** | **name rather than crash** — a stack trace sends one debugging the tool instead of looking for the file | A148, A149 |
| **⑦** | **name the fault, not merely the object** — *naming the object without naming the fault leaves one searching the whole object* | A151 |
| **⑧** | **tell what it saw from what it could not read** — otherwise it **accuses the corpus** of its own blindness | A153, A154, A157 |
| **⑨** | **assert nothing about emptiness** — *an empty set satisfies every universal claim* | A79, A126, A130, A132 |
| **⑩** | ✅ **measured** — **carry no written number** in its success line — *one checks what turns red, one reads what turns green* | A131 |
| **⑪** | **play what it WOULD SAY, not only what it keeps silent** — its alarm branch is visited by no green run, and that is therefore where its faults live | A157 |
| **⑫** | **prove the REASON, not the redness** — an arm trying only the exit code is green as soon as the guard refuses, *for any reason at all* | A164 |

⚠️ **These requirements are not a checklist: they are that many distinct ways of returning the same
green.** ⛔ *This sentence carried "These ten" — a written number, in the very paragraph that argues
against them two lines below (A157).*
That is what makes them hard to see — none announces itself, and the repository took **seventy
arbitrations** to meet them all.

🔑 **And there is no written count here**, deliberately: this list will grow, and *a number one does
not write cannot go stale* (A146).

📌 The **register** keeps the history of each one — the fault, its measurement, its date. This page
keeps **the rule as it stands today**. *The same writing is a proof in a journal and an instruction in
a manual* (A146).

---

## ⛔ A clause comparing the written with the measured is played **three** times

**To be read before writing a concordance clause, and that is why this section exists.**

This repository counts **six** clauses confronting a number written in the corpus with a measurement:
steps, families, `D` obligations, acts, compile refusals, and the three promises of the cousins. Each
can fail in **three** ways, and all three must be played:

| What one breaks | What the clause must say |
|---|---|
| **the written** — the document's number | `REFUSED`, naming **the written and the measured** |
| **the measured** — the object counted | `REFUSED` too, in the other direction |
| 🔴 **the instrument** — the clause itself, blinded | `GUARD IN DEFAULT`, **never a refusal** |

> **An instrument that finds nothing and an empty object return the same count, and it is the
> instrument that must prove the difference.**

⚠️ **The third is the one people forget**, and its cost is the highest: a blinded clause **accuses the
corpus** of a wrong count. The reader will go and fix a correct document — and the fix, this time,
will be wrong.

📌 It happened: four clauses carried this safeguard **by imitation**, the fifth did not, and it accused
`07-three-cousins.md` at its birth (A153, A154). *What one holds by imitation, the next person does
not imitate.*

---

## ⛔ Every universal claim carries its non-vacuity witness

**To be read before writing a new guard, and that is why this section exists.**

> **An empty set satisfies every universal claim.**

⚠️ This sentence already lived **ten times** in this repository — in a comment in `store.rs`, in the
text of a refusal vector, in three register entries, in two harnesses. **Never once at the place where
one writes a guard.** So it was rediscovered **four times**, each time as a novelty:

| | What passed green on emptiness |
|---|---|
| **A79** | the purge trial with zero writes — *any store passed, including the one that erases everything* |
| **A126** | `compensation.crosses=no`, satisfied by a port **that projects nothing** |
| **A130** | `compile_fail("tests/refusals/*.rs")`, **green on zero files** — the harness that proves the refusals |
| **A85** | the forbidden-list guard, green **while reading almost nothing** — hence the canaries |

🔑 *A rule repeated ten times at the leaves is not a rule placed: repetition is not position.* A reader
meets it **after** writing their guard, in somebody else's justification, never before.

⟹ **The obligation, in one line**: a guard asserting something about **all** of a set it discovered —
a glob, a folder, a table read — must **prove the set is not empty**, by one of these three shapes:

1. an **expected count**, written in the guard and confronted with what it finds (`EXPECTED`);
2. a **canary** — a witness known to be present, whose absence puts the guard in default;
3. a **positive arm** in the same set — something that must **cross** where something else must be
   refused.

⚠️ **And this is no matter of style.** An empty guard and a satisfied guard return the **same green**,
and it is the green one reads — *one checks what turns red, one reads what turns green* (A131).

---

## The chain

**The whole chain runs in a single gesture**: `sh tools/verify.sh` — **twenty-seven steps**, from the
repository's forbidden list to the golden case on its **four** targets — native, browser, UniFFI,
TypeScript — by way of **clippy on all flags**, the **comparison of the two surfaces** (A81), the
**cleanliness that is not borrowed** (A91), the **faults known in the dependencies** (`advisories.toml`) and **each crate's Rust floor** (A92, A95, A96) — measured
**lock in hand and all flags**, with no fallback.

📌 **The floors differ, and that is the truth rather than an average**:

| Crate | Floor | |
|---|---|---|
| `ad-hoc-ab-ante-core` · `ad-hoc-ab-ante-mcp` | **1.75** | what a consumer imports — measured on all flags |
| `ad-hoc-ab-ante-wasm` | **1.85** | `wasm-bindgen-macro` requires ≥ 1.77; 1.85 is the **measured** floor, not the true minimum |
| `ad-hoc-ab-ante-ffi` | **1.85** | likewise, with or without the tool flag |

⛔ **No inheritance**: the workshop declares none any more, and **a manifest without a floor turns the
chain red**. *A fallback that guesses a promise manufactures it.*

⚠️ **Some steps may be SKIPPED**, for want of a tool — and the summary then refuses the word "clean",
names them, and says what is missing. *A step that tried nothing and a step that tried everything do
not yield the same word* (A78).

⚠️ **And it no longer yields the same word for a green step and a skipped one.** Two steps depend on a
tool that may be missing; their absence is not a fault, but it is not a proof. The summary **names**
them and refuses the word "clean" (A78). The compile-refusals step calls **both** suites: **ten
programs**, six in the core and **four** in the binding. *A compile trial added without being called
by the chain does not exist.*

---

## Where each requirement is proven

| # | Proven by |
|---|---|
| **C25** | `tools/check-guards.sh` — the repository's guard blinded **one territory at a time**: it must refuse. Three canaries **built at run time** and **territory-unique**, or they would find themselves inside the guard itself (A85, A86) |
| **C26** | the *"Formatting"* step of `tools/verify.sh` — `cargo fmt --all --check`, **never `cargo fmt` alone**. Witness arm played: a misaligned line turns the chain red, restored it releases |
| **C27** | `tools/check-guards.sh`, **third arm** — the **surface** guard tried by planting: an unnamed public item, an uncited refusal, a requirement without a trial. Control of the control played: guard neutralised ⟹ the arm fails (A112) |
| **C28** | `tools/check-ci-contract.sh` — three clauses, **one reading witness**, and one witness arm per clause. The first pattern found **its own documentation**; fixed to look for the **declaration**, not the mention |
| **C29** | `tools/check-guards.sh`, **closure** — a new guard with no arm turns the witness arms **red, naming it**. Played: `check-probe-without-arm.sh` ⟹ refusal; removed ⟹ green |
| **C30** | `tools/check-spec-surface.py` — *"N concordant steps"*. Witness arm **in both directions**: the document that lies ⟹ refusal; the chain that gains a step without the document following ⟹ refusal |
| **C31** | `tools/check-spec-surface.py` — **154 items** instead of 137, ⚠️ a **historical** count: that is what A119 measured then, and the public fields were not yet in it (A156). The current count is **returned by the guard**, never written here. Two **adversarial witnesses of the second kind**, `append` and `chain_bytes`, which live in a `pub trait` without carrying `pub`: without them, a blinded extractor returned a green of 137 |
| **C32** | `tools/check-guards.sh`, **the other direction** — the contract's guard removed from disk: the arm names it and **exits before** a single `ok` is printed. Played: removed ⟹ named refusal; restored ⟹ green. Before this closure, the arm credited the absent guard with a refusal |
| **C36** | `tools/check-spec-surface.py` + a permanent witness arm — `Seven families` mutated to `Six families` ⟹ refusal; restored ⟹ green. Bit at its birth on `spec/08`, which announced **7 and 8** |
| **C37** | `crates/*/tests/compile_refusals.rs::the_refusal_count_is_the_one_announced`. Played: the binding's **three** refusals moved out of the folder ⟹ the old harness returned `1 passed` |
| **C38** | `verify.sh`, `check-forbidden.sh`, `check-guards.sh` — the numbers come from counters. 🔴 What proved it: the guards line announced **FOUR**, the measurement returns **three** — it was counting **arms** and saying "guards" |
| **C39** | `spec/05-conformity.md`, section *"Every universal claim carries its non-vacuity witness"*. 🔴 The sentence was already **ten times** in the repository, and the class was rediscovered **four times** |
| **C40** | `tools/check-void.sh` — four guards on a skeleton with nothing to guard, **four cries**. Its own witness: it refuses to conclude if a guard **already** cries on the complete repository. Arm played in `check-guards.sh` |
| **C42** | `check-guards.sh`, **two loops**. Played: a new probe returns **two** named refusals — no arm, and no call in `verify.sh`. ➕ measured: the whole chain leaves the tree **identical**, `git status` before and after |
| **C43** | pass `33539672310` on `786aa52` — **18 `ok`, 0 FAILED, 0 skipped**. ⚠️ A pass names **a fingerprint**, never a branch |
| **C44** | `tools/check-spec-surface.py` — the `D`s counted in `05`, confronted with what `07` announces. Played: the written count lowered by one ⟹ named refusal, with both numbers |
| **C46** | `tools/check-spec-surface.py`. Played on both. 🔴 The clause bit at its birth on **its own** confusion: the word "refusal" carried **two** counts of the corpus |
| **C47** | `tools/verify.sh`, last step — real fetch, and the **lock must carry the fingerprint** `?branch=main#…`. ➕ the token's expiry, **red at D-30** |
| **C48** | `tools/check-forbidden.sh` — every `M_*` must appear in a call to `search`. Played: unwired ⟹ named refusal; rewired ⟹ green |
| **C49** | `tools/check-spec-surface.py` — `spec/09` and the consumer's manifest. Played: fingerprint restored ⟹ refusal naming file and line |
| **C50** | absence and fingerprint return **two distinct sentences**, played separately. ➕ the **skip** of the `git` route played in both regimes — named skip, then fatal in strict mode |
| **C51** | `INPUTS` + `read_input()`, which **refuses every undeclared read**. Nine inputs removed one by one ⟹ nine named refusals. 🔴 The closure bit **twice at its birth**: an inconsistency of shape, and a real oversight |
| **C52** | `check-guards.sh`, arms ③ and ④ — the input is checked **before being mutated**. Played: `spec/05` then `README.md` removed ⟹ refusal naming the file, **with no tool noise** |
| **C53** | `tools/verify.sh` — one **log** per step, whose end `verdict` prints. Played: `golden-case.txt` removed ⟹ the `include_str!` line shows; `spec/09` removed ⟹ the guard's named refusal |
| **C54** | five steps routed to the log, including **the `git` route, which had escaped its own fix** — the converter's window was five lines, its verdict is at seven. Only **four presence probes** stay silent, and their silence is correct: *a probe makes one skip, and a skip already carries its name* |
| **C55** | `tools/check-spec-surface.py`. Played **on each of the three**: `21→20`, `15→14`, `6→7`. 🔴 The clause **accused the document** at its birth while its own split returned zero |
| **C56** | the **six** clauses refuse when their own measurement is zero, with **`GUARD IN DEFAULT`** and not a refusal. Played: split blinded ⟹ the clause accuses itself |
| **C57** | `tools/check-spec-surface.py`. Played **three times**: a cross-reference to a number that does not exist ⟹ refusal; an arbitration removed ⟹ gap named; **a shape removed from the extractor** ⟹ four gaps named |
| **C58** | `tools/check-spec-surface.py`. 🔴 **Ten fields** were named nowhere, including `Entry.body` and `SideBySide.mine`/`theirs`. Played: an unnamed field ⟹ refusal; **an unknown `pub` shape** (`pub static`) ⟹ guard in default |
| **C59** | `tools/check-names.py`, arm in `tools/check-guards.sh`. 🔴 Born of a **template leak**: `BS` written instead of `chr(92)` in an alarm branch — valid Python, green everywhere. Played **three times**: the original fault restored ⟹ refusal; a name placed in another function ⟹ refusal; a name buried under `for`/`if`/`with`/`try` ⟹ refusal. Does **not** walk the void probe: it reads neither `crates` nor `spec`, and would rightly stay green there |
| **C60** | `tools/check-guards.sh`. Measured: **no** success line carries a written number. Played **twice**: a planted written number ⟹ seen; a **substituted** number (`%s`) ⟹ left silent, because that is a measurement and not a claim |
| **C61** | `tools/check-names.py`, arm in `tools/check-guards.sh`. 🔴 The instrument born in A157 **counted files, never names**: a hole in its walk would have left it green. Played: the walk no longer enters the loops ⟹ **91 names never looked at**, the gap named, refusal; hole filled ⟹ releases |
| **C62** | `tools/check-void.sh`. 🔴 The exemption of `check-names.py` lived in a **comment in another file**. 🔴 The success line said *"N guards out of N"* — **the same counter twice**. 🔴 The failure summary *always* said "a guard congratulates on the void". Played: a new guard neither tried nor exempted ⟹ refusal **naming the guard and the fault** |
| **C63** | `tools/check-forbidden.sh`, arm in `tools/check-guards.sh`. 🔴 The success line said *"N patterns, as many probes"* — `$patterns` being incremented **inside** the self-trial. 🔴 And the witness discovered that the closure read `^M_[A-Z]+=`, **blind to digits and to the underscore**: `M_JETON_LONG` escaped it entirely. Played: a declared pattern not tried ⟹ *"7 declared, only 6 tried"* |
| **C64** | `tools/check-spec-surface.py`, arm in `tools/check-guards.sh`. Played: `C30` removed from **both** tables ⟹ gap named in both; a requirement written `**C 64**` **inside** the table ⟹ residue named. ⛔ **Placed after the pairing on purpose**: before it, it took the work of `C26`'s arm, which stayed green while trying something else |
| **C65** | `tools/check-guards.sh`. 🔴 **Zero arms out of twenty** tried the reason. The `because()` judge paid off on the first run: **one masked arm** (announced on the self-trial, proving the closure), **two arms bypassing** the common runner, and **one accented fragment** that Python's output under Windows does not render. Played: absurd fragment ⟹ refusal |
| **C66** | `tools/check-guards.sh`. 🔴 A guard named **only in comments** satisfied BOTH closures — it passed for having an arm and a caller. ⛳ Only A161's closure saw it, because it requires **structural membership**. Played: guard in a comment ⟹ **two refusals**, each naming its fault |
| **C67** | `tools/check-spec-surface.py`, arm in `tools/check-guards.sh`. 🔴 **Twenty-six items out of 175** were touched by no trial — including `Waypoint`, `StatusDisagreement` and `Purgeable` entirely. **Twenty new trials** close them; the chain goes from **121** to **143**. Played: an item named and not played ⟹ refusal naming it |
| **C68** | `tools/verify.sh`, **last** step — placed in the middle, it guarded only the first five (A168). 🔴 `regenerate` **writes** `conformity/vectors.txt` — the ports' reference — and was harmless only through its `#[ignore]`, which **nothing guarded**. Played **twice**: attribute removed **and** code derived ⟹ the file changes on disk; and a **late** write ⟹ caught, with the file named |
| **C69** | `tools/check-ci-contract.sh`, arm in `tools/check-guards.sh`. 🔴 The contract tried strict mode, the single trigger and the floors — **never the execution**. Played **three times**: invocation removed ⟹ refusal; reduced to a step's **`name:`** ⟹ refusal *(it used to pass: my filter missed the `- name:` form)*; reduced to a **comment** ⟹ refusal |
| **C70** | `tools/verify.sh` (`BENCH_FLOOR`) and closure in `tools/check-guards.sh`. 🔴 The **ten** trials of the external consumer were counted **nowhere**: `cargo test` returns green on zero trials, so an emptied bench left green the one step that proves use **from outside**. Played: emptied bench ⟹ `cargo test` returns **0** and the floor refuses; new detached manifest ⟹ **two** refusals, *"the chain does not run it"* and *"the floor count does not follow"* |
| **C71** | `tools/verify.sh`, `tools/check-guards.sh`, `tools/check-void.sh`. 🔴 Under Windows, a Microsoft Store shortcut occupies the name `python`, satisfies `command -v` and exits with **49**: the two "guarded" steps crashed instead of skipping, and the one from A157 had **no** guard at all. Played: machine without python ⟹ **5 NAMED SKIPPED steps**, exit 0; **and the CI's strict mode refuses them** |
| **C72** | `tools/check-spec-surface.py`, arm in `tools/check-guards.sh`. 🔴 The branch that **reads a date** had **never run** — `expiration: none` from the start — and will run for the first time **the day the owner acts**. `2026-02-30` satisfied the pattern and made the guard **crash**; a past date returned *"near, −5 days"*. Played: the **six** shapes ⟹ six named states, no exception |
| **C75** | `tools/check-spec-surface.py`, arm in `tools/check-guards.sh`. Played: an invented name in the diagram ⟹ refusal; a labelled call to a method that does not exist ⟹ refusal; mangled fence ⟹ guard in default |
| **C78** | `tools/check-spec-surface.py`, arm in `tools/check-guards.sh`. 🔴 It bit on its FIRST run, on a real fault: `agreement_degree`, given as `ad-hoc-ab-ante-ffi`'s surface, removed in A176 — the fifth stale entry of that class in three days. Reads **seven declared sections**, **table rows only**, against the identifiers alive in **code lines** (comments excluded, or a comment recording a removal would keep its own name alive). Played: an invented name in a surface row ⟹ refusal naming it; a renamed heading ⟹ guard in default, never a green |
| **C79** | `tools/check-forbidden.sh`, arm in `tools/check-guards.sh`. 🔴 The identifiers layer had its own path — a loop whose body read `$pattern`, a leftover of `search`, instead of its own variable: it searched the token's shape **twice** and **never** a French identifier, for six days. Three guards could not see it: the closure accepted a loop **header**, the canaries cover territories, and **no arm planted that fault**. Now: one single path, the closure anchored on a line beginning with `search `, and a sixth arm. Played: `pub fn f(graine: u64)` ⟹ refusal naming it |
| **C80** | `tools/check-tree.py`, arm in `tools/check-guards.sh`. Played: a folder nobody decided ⟹ refusal; a folder README without its limit ⟹ refusal; both restored ⟹ it releases |

## Publication

⛔ Every manifest carries `publish = false`. **A publication on crates.io is never withdrawn**: it leaves
future resolutions, and the content stays served to whoever already locked it (A99). The
owner lifts that line at each publication (A202), and the crates go in the order of their dependencies: `core`; then
`envelope` and `http`; then `zone` and `host`; then `link`. `mcp` goes any time after `core`, and
`host-sqlite` after `host`. Until then, `cargo publish --dry-run` refuses, naming the cause.

> An irreversible decision protected by memory is not protected.
