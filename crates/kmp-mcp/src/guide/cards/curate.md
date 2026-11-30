Curate the relations of an about with Jev as a second reader; you write them.

1. Review. Nothing is written:

```json
{"mode":"review","about":"<about>",
 "dimensions":{"scope":"abouts","abouts":["<about>","<other-about>"]}}
```

2. Read `missing` (pairs nothing declares) and `suspect` (declared relations
   whose why Jev doubts). `suggested_rel` is Jev's choice among fixed options:
   a suggestion, never a reason. Pairs with `proposed_by:"jev"` carry no kernel
   signal, so read both memories before you believe them.
3. Page the same frozen review with `review_token` and `page.cursor` from
   `next_actions`. A new review reads and judges again.
4. Declare what you confirm with `mode:"apply"`, `review_token`, `actor` and
   `accepted:[{item_id, why, evidence}]`. The why and evidence are yours. Items
   Jev doubts return unwritten in `curate.doubted`; correct them or resend them
   with `confirm_doubted:true`. `needs_review` resumes through its next action.

5. `mode:"paths"` keeps the facts Jev judges on the way from `from` to `to`
   (with `to`, at most 22 facts within four hops of either end), asks for each
   one's direct consequence and joins those steps to declared relations into
   chains, frozen under `review_token`. `mode:"labels"` proposes values the
   about already uses for the facts in `focus`; apply them with `kmp_relabel`.

Across abouts only `same_event_as` and `same_entity_as` are suggested, and a
call writes only items whose `from` belongs to `about`. Jev is opt-in per store (`typesafe.json` beside it, `TYPESAFE_API_KEY` set; `OPENROUTER_API_KEY` when it names `"provider":"openrouter"`).
Without it you get kernel pairs untyped and no audit. The selection's fact
text is sent to TypeSafe (through OpenRouter with that provider). Embedded store only.
Complete calls: `guide:kmp-agent:example:curate-review`.
