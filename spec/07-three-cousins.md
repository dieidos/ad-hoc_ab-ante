# 07 — Three cousins, and where we part

> **State: held** where the table says 🔒, **promised** where it says 🤝.

This protocol borrows well-known mechanisms: you subscribe, you chain entries by digest, you work at
home before sending. Somebody who recognises the mechanism will infer the intention — and will be
wrong.

> **A borrowed mechanism carries the reputation of its original use.** Whoever recognises the shape
> believes they know the purpose, and stops reading.

This is the document one hands to whoever says *"ah, it's pub/sub"*, *"it's a blockchain"*, or *"it's
Git"*. It is written to be understood by a child, and that is deliberate: a distinction one cannot
explain simply is not yet understood.

> **How to read the tables.** 🔒 = **the type holds it**: the program that breaks it does not
> compile, or the call is refused naming the cause. 🤝 = **the consumer promises it**: the crate
> offers it and tries it, but cannot impose it.
>
> *One does not promise more than one holds* — and a story that does not tell the two apart ends up
> making people believe everything is guaranteed.

---

## First cousin — the subscription

### The story

You know the **school loudspeaker**. You put your name on a list — *"me, I want the football news"* —
and when there is football news, the loudspeaker says it. To you and to everyone on the list, exactly
the same.

The loudspeaker does not know you. It does not know whether you are listening. It has never prepared
anything for you. And if you answer it something, **it changes nothing at all** about what it will
say tomorrow.

Picture instead a **big drawing** that friends make together, over weeks. Each one comes by when they
can.

*Ad hoc* means **"for this moment"**: you arrive, you look, and you add your bit — because of
something *you* saw today. Nobody could have guessed it.

*Ab ante* means **"from what was already there"**: when you arrive, the drawing is not blank. And
sometimes there is **a little note pinned for you** — *"we're stuck on the roof, you know about that,
what do you think?"* — with written on it **why it is you**, **why now**, and **what is expected**.

And here is the conjuring trick: **your bit of drawing becomes the next friend's "already there".**
With the loudspeaker, speaking and listening are two separate things that never touch. Here, it is
the same circle.

### Where we part

| | Subscription | ad hoc & ab ante | |
|---|---|---|---|
| Direction | one only: it goes out to you | two: you pull, **and** somebody prepared for you | 🤝 |
| For whom | the same for the whole list | **prepared for you**, with its reason and its expected reply | 🔒 |
| Effect of your answer | none | it becomes the next person's "already there" | 🤝 |
| Your private side | no such notion | nothing crosses without your consent — **held by the type since A178**: `project` requires the crystallization | 🔒 |
| Disagreement | the last one overwrites | **both stay** (A4) | 🔒 |
| Authority | the message arrives as is | a decision **never reaches somebody directly** (A5, A54) — and looking is done at the level the authority grants (A178) | 🔒 |

> A subscription carries messages; this protocol turns a circle — where being prepared and bringing
> something new are the two halves of the same gesture.

---

## Second cousin — the chain of digests

### The story

You have **a notebook of your own**, pages numbered. On each page, a little stamp made from the page
before. If somebody tears out page 7, page 8's stamp no longer matches: **you see it straight away.**

That is exactly the blockchain's trick, and we use it too. After that, everything changes.

**A blockchain is the great ledger of the village square**: an enormous book everybody copies at
home. And since nobody trusts anybody, there is a rule — when two versions disagree, **a crowd
votes**, and the losing version **disappears**. That is on purpose: it exists so that there shall be
one single truth, and it is ready to make the other one disappear to get it.

**Our notebook is in your pocket.** Nobody copies it. The stamp is not there to prove to strangers
that you are honest: it is there so that **you** notice if a page has gone missing, or if the machine
stopped in the middle of a word. It is a protection against **accidents**, not against liars.

**There is no vote.** When two friends disagree, we keep both, side by side, the same size. The
protocol was built **never** to choose; the blockchain, to choose **always**.

**One can forget.** You can say *"erase everything about me"*, and there is even a shrewd check: we
also look that we have *not* erased somebody else's business along the way — because erasing
everything and erasing the right thing make the same silence (A32). A blockchain cannot forget. Ever.

And one small thing that says it all: on a blockchain there is **one single queue** for the whole
world. Here, order exists only **inside a space**; two spaces have no need to agree, they do not even
look at each other (A21, A29).

### Where we part

| | Blockchain | ad hoc & ab ante | |
|---|---|---|---|
| What the chain is for | proving to strangers that nobody cheated | **protecting against accidents**: a torn write, a lost entry | 🔒 |
| Who holds it | everybody copies one | **each their own** — the crate has no broadcast mechanism at all | 🔒 |
| Disagreement | consensus: one branch wins, the other **disappears** | **both stay**, nobody arbitrates | 🔒 |
| Forgetting | impossible by construction | **purge mandatory**, with **three control arms** (A32, A74) — *one obliges and checks, one never executes* | 🤝 |
| Order | one only, global | **one journal per space**; two spaces ignore each other (A46) | 🔒 |
| Publication | immediate, worldwide, final | **nothing crosses without consent**, and that is a sentence — the crystallization is the only door (A178) | 🔒 |
| Trust | one assumes everybody lies | identity is established elsewhere; **the written name is never a proof** | 🤝 |

> A blockchain is a machine for manufacturing a single agreement between people who distrust each
> other. This protocol is a machine for keeping disagreements alive between people who cooperate.

They borrow the same little trick — the stamp from one page to the next — for opposite reasons: one
so that no stranger cheats, the other so that no accident goes unnoticed.

---

## Third cousin — version control

By far the closest, and therefore the most misleading.

### The story

Git is what one uses when several people write a story together. Each has **their own copy**. You
work at home, undisturbed. When you are happy, you **choose** what you send — not everything, just
what you want. And each page carries its stamp.

Our protocol does **exactly the same** on those three points. A notebook of one's own, one chooses
what leaves, stamps to check with. That is why one must see clearly the four places where we part.

**One — Git stops dead when you disagree.** If you and your friend changed the same sentence, Git
blocks everything: *"I am not moving until one of you two has erased the other's sentence."* For it,
a disagreement is a **breakdown**, and somebody has to lose. Here, a disagreement is **a page of the
drawing**: we keep both, and **there is no button to merge them**. Not *"we forgot to add one"* — we
refused.

**Two — Git never asks anybody anything.** It files and it carries. It will never tell you *"we're
stuck on the roof, answer before Friday"*. Git has no word for that, because it does not deal with
people: it deals with files.

**Three — Git can rewrite the past.** It has a command for that, and it is also how one loses
somebody's work without noticing. Here, impossible: to withdraw, one **adds** a page saying "I
withdraw what I said". *One entry more, not one entry less.*

**Four — Git merges two versions of the same text; we compare two things of different natures.** On
one side your complete page, with its number and its stamp. On the other a **sentence** come back
from the shared drawing, which has neither number nor stamp — because the drawing keeps only the
sentences (A20). These are not two versions of the same thing: it is your draft, and what the group
said out loud. One cannot glue them together; one can only **show them together**.

### Where we part

| | Git | ad hoc & ab ante | |
|---|---|---|---|
| Conflict | **a breakdown to repair** — somebody must give way | **a legitimate state**: both stay, no interface to resolve | 🔒 |
| What is compared | two versions of the same text | a **local entry** and a **collective statement** — two distinct types (A50) | 🔒 |
| Solicitation | none | **a question is prepared for you**, with reason, expected reply and expiry (A55) | 🔒 |
| Rewriting the past | possible, and common | **impossible**: one undoes by adding (A39) | 🔒 |
| Forgetting | does not know how | **purge mandatory**, tried with its **three** control arms | 🤝 |
| The author | the annotation is authoritative | the written name **is never a proof** | 🤝 |
| Order | one queue per branch | **one journal per space**; two spaces ignore each other | 🔒 |
| Consent | you push text | you accept that **your words become collective and are attributed to you** | 🔒 |

> Git is made so that everybody ends up with the same text. This protocol is made so that people who
> will not agree can work together anyway — and so that their disagreement survives instead of being
> repaired.

---

## What the three have in common, and we do not

Each of the three cousins, in its own way, **makes things converge**. The subscription converges on
the last message. The chain converges by a vote. Version control converges on a single text.

**This protocol does not converge by force.** That is its one genuinely new idea, and all the others
follow from it: if it does not converge, it must keep both versions; if it keeps both, somebody must
be solicited to settle it; if it solicits somebody, the solicitation must carry its reason and its
expiry; and if it attributes a contribution to a person, that person must have said yes.

> Three cousins that repair disagreement. A protocol that carries it.

---

## The rhizome adds a fourth question: who is in the middle?

| | Who holds the middle | What happens if it goes |
|---|---|---|
| Subscription | the publisher | nothing is published any more |
| Blockchain | everybody, all at once | nothing, and nothing is ever forgotten |
| Git | whoever holds the reference copy | each keeps a copy, and somebody must become the reference |
| ad hoc & ab ante | **whoever hosts this zone, and the members know who** | this zone stops or is handed over; the others do not notice |

It is a middle for one cooperation, agreed upon, and temporary ([`11`](11-rhizome.md)). Handing it over is
still proposed ([`15`](15-agreement.md)).

---

## A fourth relative: the homonym

There are other *contribution journals*. They chain their versions by digest, author and rank included.
Described that way, they are ours word for word. Then one looks at what they do with disagreement.

| | The homonym | Ours |
|---|---|---|
| Two versions contradict each other | **it resolves**: one current version | **we keep** both, and no method resolves them |
| Undoing | **replaces** | **adds** a compensation |

**Same words, opposite properties.** Pour a disagreement into a journal that resolves and nothing breaks: it is
settled, and nobody settled it. Before connecting two journals, read what each does with a contradiction, not
what each is called.

The same trap waits in the `author` field. It is kept for reading. Whoever authorises something because of it
has believed a name (🤝).

---

## Six promises out of twenty-one rest on the consumer — across the three tables

⚠️ **The count bears on the three cousin tables, and not on the whole file.** What a consumer must prove is
counted elsewhere: [`05`](05-conformity.md) carries **thirty-two** under the name `D`.

The count, then: of the twenty-one rows across the three tables, **fifteen are held by the
type** and **six by the consumer** — the purge and the author, which each come back in two tables,
plus the two-way direction and the loop, which the crate offers without being able to impose them.

This is no design defect, it is a frontier: the protocol cannot purge a store it does not know, and
it cannot stop somebody from trusting a field they have been told not to believe. **What it can do,
it does; what it cannot, it says here rather than letting it be assumed.**
