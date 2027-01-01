# 00 — The sketch

> **State: history.** It binds nothing. What it became is told in [`11`](11-rhizome.md).

> ⚠️ **This file is a historical transcription.** The words appearing in it are the
> **labels of the original drawing**, restored as they stand. **They are not the protocol's
> vocabulary**: no type, field, variant or gesture of the crate takes up a label from this sketch,
> and no cross-reference links the two. The protocol's vocabulary is defined in
> [`02-core.md`](02-core.md), and there alone.
>
> A transcription one paraphrases stops being a transcription: it can no longer be confronted with
> its original, and one loses the only thing that made it checkable. That is why the labels stay
> verbatim.
>
> ⛳ **A184 does not touch them either.** The prose of this file is in English like the rest of the
> repository; the **labels are evidence**, not prose, and translating them would destroy exactly
> what makes this document worth keeping. Some are French in the original — `Connexion ad hoc`,
> `Recommandations ab ante` — and they stay so.

The protocol comes from a single vector sketch, with no prose: thirty labels and about twenty
connectors. It was never accompanied by any text. What follows is its **reconstruction by
geometry** — word positions, segment paths, arrowhead orientation — established independently by
three readings that agree.

This document says what the sketch **shows**. It does not say what to do with it: that is the job of
the register and of the core.

## Five columns, not two wings

The obvious first reading — two symmetric wings around a spine — is wrong. The abscissas fall into
five clean clusters.

| column | content |
|---|---|
| **ad hoc engine** | Reducers/Store · Fusion · Casual Ideas · Subscribe |
| **User 1's client — they pull** | Local Storage · Connexion ad hoc · Display · Online |
| **central spine — the only write path** | Server → Control access → Write → Locally |
| **User 2's client — they are pushed to** | Push · Notifications |
| **ab ante engine** | Ask · Recommandations ab ante · Targeted Ideas · Decision · Observant |

`User 1` and `User 2` are **two distinct people**. The `Server` is therefore a **router between
peers**, not merely a source: one conceives and pulls, the other is solicited and receives prepared
matter.

## What the arrows establish

```
        Casual Ideas ──┬──▶ Reducers/Store ──┐
                       │                      ├──▶ Fusion ──▶ Display ──▶ User 1
                       └──▶ Local Storage ────┘
        Subscribe ◀── Connexion ad hoc ◀── User 1        (and  Server ──Pull──▶ Subscribe)

        User 2 ──▶ Ask ──▶ Recommandations ab ante ──▶ Observant ──▶ Notifications ──▶ User 2
        User 2 ──▶ Decision ──▶ { Observant , Targeted Ideas }
        Targeted Ideas ──▶ { User 2 , Observant }        (and  Server ──Push──▶ Ask)
```

Three facts the drawing settles and that no intuition supplied:

- **`Subscribe` is a sink, not a link.** It receives from `Connexion ad hoc` and from `Pull`; the
  line joining it to `Casual Ideas` has **no** arrowhead.
- **`Casual Ideas` goes out to two targets in parallel**, and **`Fusion` has exactly two inputs**.
  So it is neither a replay alone nor a reconciliation alone: it is both.
- **`Recommandations ab ante` feeds `Observant`**, and not the other way round.

## The central invariant

**`Decision` never reaches a person directly.** The drawing carries no `Decision → Notifications`
edge: the decision feeds `Observant` and `Targeted Ideas`, and it is `Observant` — alone — that
reaches `Notifications`.

> The decision does not notify; observation notifies.

That is what prevents a recommendation from arriving with the authority of a decision taken.

## The symmetry, and its asymmetry

| ad hoc | ab ante |
|---|---|
| `Pull` / `Subscribe` | `Push` / `Ask` |
| `Casual Ideas` — broadcast, unaddressed | `Targeted Ideas` — addressed |
| `Fusion` — private reduction | `Observant` — collective observation |
| `Display` — synchronous, the screen | `Notifications` — asynchronous, attention |

The most telling fact of the sketch is not in the labels: **there is no container at all on the ad
hoc side**, and two on the ab ante side. The whole local mechanism — journal, reduction, fusion,
display — is drawn in the open, on the side of whoever pulls.

## One reservation, and it carries far

`Display` and `Notifications` are **two surfacing terminals**, not two people and not two properties
of a regime. The sketch places them under two distinct clients because it draws one case; it does
not establish that an ab ante regime must end in a notification. The register settles this point
(A5) in the direction of the weakest drawing: **the terminal belongs to the consumer**.

## What became of it

Written in December 2026, beside the drawing and not inside it (A220).

| In the drawing | Today |
|---|---|
| one reads (`Pull`, `Subscribe`), the other is asked (`Push`, `Ask`) | held, both ways: [`12`](12-http-binding.md), [`13`](13-held-read.md) |
| `Control access` before the server | held: tickets, signatures, invitations |
| the decision does not notify | held by the type: [`02`](02-core.md) |
| `Fusion` brings two flows into one | **left behind on purpose**: two views that differ stay side by side |
| `Decision` feeds the next `Targeted Ideas` | the circle is not closed yet: [`17`](17-the-loop.md) |
| `Recommandations ab ante` are prepared by somebody | an application's work, not the protocol's |
| `User 1` and `User 2`, with a server between them | the roles are exchanged, and any participant may host: [`11`](11-rhizome.md) |

The drawing shows no consent, no end, no disagreement and no secrecy. They came from use. It keeps one lead over
everything written since: **it fits on one page.**
