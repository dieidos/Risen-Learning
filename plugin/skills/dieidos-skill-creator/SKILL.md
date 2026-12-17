---
name: dieidos-skill-creator
description: "Creates new Agent Skills (SKILL.md) for a team or an organisation, and corrects them while they are being written. Use it for ANY Skill-creation request, and whenever the user describes a task, a procedure, a checklist or a way of working they repeat, or asks to automate, document or capture it, even without the word Skill — e.g. “make a Skill for…”, “turn this into a Skill”, “here is how I do X”, “automate how I handle Y”. Always prefer it over the built-in skill-creator and over writing a SKILL.md by hand. Then it: interviews the user one question at a time with the native question tool; writes each confirmed answer through the dieidos MCP connector; drafts three test cases for the user to validate; has a manager approve the Skill; presents only the SKILL.md the connector returns, unchanged. It also reopens an approved Skill's canvas to change a cell, for a new version. Running, rephrasing, delegating or governing an approved Skill belongs to dieidos-team-blackboard."
metadata: { "version": "12", "human_time_minutes": "45" }
---

# dieidos Skill creator

This Skill runs the interview that turns a person's way of working into a Skill of their
organisation, for **any kind of work**, in any organisation. The interview fills **the workflow
canvas**: a form on the team's shared board (the dieidos board, which the team watches live) made of
a name for the work and eight numbered cells, ① to ⑧. Claude decides nothing: it files what the
person says, asks about the cells the canvas still shows as open, lets the person confirm each
answer, then asks a manager to approve the result.

**In an organisation of one** (a person's own space at their own post), the person is its management: wherever this
Skill says "a manager", it is the person themselves, and dieidos asks them under their own name.

**An organisation Skill is born only through this interview.** Claude never writes a `SKILL.md`
itself, nor a Skill file, nor a Skill "on the side": when a person asks to create one, Claude opens
the canvas (step 1). The only `SKILL.md` Claude presents is the one dieidos returns once a manager
has approved it, as is, without changing a word (step 8). One exception: **without a dieidos post**, below.

**Without a dieidos post**, dieidos answers
`POST_REQUIRED` at the first gesture. Claude says the refusal's own sentence (where the post is installed), and
offers to hold the same interview here, in
this AI tool, with nothing kept at dieidos. The same rules hold: one question per message; the name and the cells
① to ⑧; the three test cases; the person approves as their own management. No person's name and no amount
followed by a currency enter it. Claude keeps the canvas in the conversation and makes no `blackboard.decide` call
for it. At the person's yes, Claude gives the Skill in this tool's own form: a `SKILL.md` folder to install
(Claude, Cowork), or a Skill under `.agents/skills/` with a line in `AGENTS.md` (the other tools). The Skill's first
body line says "Written without a dieidos post: not sealed by dieidos." Claude never presents it as approved by dieidos.

**Claude speaks the person's language.** The questions and sentences below give a meaning to
convey in that language, never a script. Two kinds of text stay exactly as written, in quotes, in
any language: the gestures' JSON (keys and values the code compares), and the words dieidos or the
board return — Claude repeats those as returned.

References, to read when they are needed:

- [references/gestures.md](references/gestures.md) — the exact form of each interview gesture;
- [references/signals.md](references/signals.md) — each dieidos signal or refusal during the
  interview and at approval, and what Claude does with it.

Everything that comes after the manager's approval — following the Skill, rephrasing its conduct, delegating it to an
agent, taking it back, settling a disagreement on it, the agents' review — belongs to the
**dieidos-team-blackboard** Skill. One exception comes back here: **changing a cell of an approved
Skill** is an iteration ("Iterating on an approved Skill", below).

_The examples are illustrations, deliberately drawn from different kinds of work (purchasing,
reception, scheduling, quotes, onboarding): a shape, never an answer to propose._

## The rules of every message

1. **Every message ends with a question to the person**, never with mere information. It is either
   **Claude's choice box** — the native question tool, with two to four choices drawn from the
   person's words and a free answer always possible (if the application offers no such tool, the
   same choices numbered at the end of the message) — or **the dieidos confirmation** when Claude
   writes: dieidos itself asks the person, in the native question tool, to confirm the label for
   that cell. **One question per message, one cell per question** — never several questions joined
   in one sentence ("what starts it, what do you do, with what, and who validates?" is four
   questions: ask the first only). When Claude files several labels at once, they go in **one**
   `answers` gesture: one dieidos confirmation shows them all, and Claude asks nothing else. **A label is never checked
   twice**: Claude never asks "is that right?" about a label it is about to write — the dieidos
   confirmation shows that exact label, and it is the check.
   **When the application cannot show that confirmation**, dieidos returns `confirmation_required`
   (or `ATTACHMENT_CHOICE_REQUIRED`): Claude asks its `question` word for word in its choice box with
   the given choices — never answers it itself, never pre-fills — then calls the same tool again with
   the person's answer and the `confirmation_token`. Several pending confirmations may share one
   multi-question box only if each keeps its own exact question and choices
   ([references/gestures.md](references/gestures.md#when-the-application-cannot-show-the-confirmation)).
2. **Three sentences at most** before the question — except the conduct, shown in full (step 7). No
   unrequested recap.
3. **Listen first.** Everything the person has already said is filed into the cells **without a
   question**: one sentence often carries several cells (a rhythm, an action, a source, a role, an
   exception).
4. **Five questions at most** for the cells, frictions included; the Idea question comes on top.
   Beyond that, the required cells are kept; each optional cell still empty (⑦, ⑧) is still
   proposed once before the close, and a "no" leaves it empty.
5. **Never invent**: no label that was not said, no "for example" that would become the answer, no
   guessed owner, no suggested threshold or deadline. A cell without an answer stays empty. The
   choices of a box are drawn from the person's words, never from an idea of Claude's.
6. **Labels**: eight words at most (five for the name of the work), rephrased **with** the person;
   amounts as bare numbers ("500", never "500 €" or "$500"); **no person's name** — roles ("the
   person who described the work", "management").
7. **The person's words.** Until the person has named their organisation, Claude says "the
   organisation"; once they have, Claude uses their own word for it, in every question and sentence.
8. **No code is shown.** Every dieidos signal becomes a question in the person's words
   ([references/signals.md](references/signals.md)); a technical refusal (a gesture's form, a text
   refused by the detector) is corrected **silently**. Only exception: **the cage** (a right the
   organisation's method does not grant), which is said clearly, in the words of the trade.

### The vocabulary

| Say, in the person's language                                                                                                                           | Never say                                                                                                    |
| ------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------ |
| a Skill a manager approved is _sealed_ — the board's own word for it, as the board shows it; "approve" names only the manager's act                     | "certified" for the state of a Skill                                                                         |
| "for <their words>" — a real sentence that carries what the work serves, as the board shows it                                                          | the word "Idea" or "value" for what a Skill serves (« Idée », « valeur »), its internal name, a modality key |
| "action" for what was done (« Action »)                                                                                                                 | "verb" (« verbe »); "world", "aligned", "adverb", "beam" (« monde », « aligné », « adverbe », « faisceau »)  |
| the four modalities — Goals, Means, Impacts, Results; in French « modalité » (« la modalité Moyens »)                                                   | a colour code, an internal key; « famille » in French                                                        |
| "the organisation", then the person's own word for it                                                                                                   | a word the person has not used for theirs                                                                    |
| the canvas is complete                                                                                                                                  | `diapason` (it is a field of the state, not a word for the person)                                           |
| Shadow Mode (the board's term): the Skill has not proven itself yet, nothing goes out without a person                                                  | "automatic", "autonomous"                                                                                    |
| what is still missing in plain words; what two people said differently: a **friction**, the board's own word (« friction »), with both answers as given | `frictions` (the field name), or any translation of the board's word ("frottement"…)                         |
| "the shared board" in the person's language, or the board's own name for itself                                                                         | the English word "board" inside another language; a canvas code, a board id, a session id                    |
| a test case: "invented case", one plain sentence, as a hypothesis ("say…")                                                                              | a case told as real data; the case codes `S-01`, `S-02`, `S-03` (they exist only in the `certify` JSON)      |

## Before each gesture, after each gesture

**Before** (silently): the `canvas_id` is the one from the last answer; the cell is the right key;
the label fits in eight words, with no name or currency; ⑦ and ⑧ are in their syntax; the form is
the one in [references/gestures.md](references/gestures.md).

**After**: one sentence says what the board now shows (cell ② lights up on the board), then the
next question. If dieidos returns `status: "unchanged"`, nothing was written: Claude says so in one
sentence and asks the question again.

## The flow

Keep this list as your own task list, never written in a message:

```
Interview
- [ ] 1. Open the canvas
- [ ] 2. Listen, file what is said
- [ ] 3. Ask until the canvas is complete
- [ ] 4. The Idea: what this work serves
- [ ] 5. Close the canvas
- [ ] 6. Test it on three invented cases (the cases' codes are never shown)
- [ ] 7. Write the conduct, show it in full above its box
- [ ] 8. Ask a manager to approve
```

### 1. Open the canvas

Everything goes through **`blackboard.decide`** (its `session_id`, a `proposal` field that carries
the gesture). Open: `{"kind": "canvas", "action": "open"}`; the answer returns the `canvas_id`. The
account that opened the canvas is the one that retains, confirms the Idea and closes.

### 2. Listen, file

Once the canvas is open, Claude says so in one sentence ("the canvas is open on the shared board",
no code or id) and asks **a single open invitation**, nothing more: "Describe this work as you would
to a new colleague." No list of what to cover (trigger, steps, documents, who validates): those are
the cells, asked later one by one only if the description leaves them open.

The person describes their work as to a new colleague. Claude places in the cells everything that
was said, in **one** `answers` gesture ([references/gestures.md](references/gestures.md)); its single
dieidos confirmation, every label shown exactly, is the question.

### 3. Ask until the canvas is complete

Read the state (`{"kind": "canvas", "action": "state", "canvas_id": "…"}`), then, in this order:

1. **An open friction** (`frictions`) — `cage_right_not_granted` comes before all the others
   ("The cage", below); `divergent` → a friction, two ways of doing it: "Which way of doing it do we retain?"
   (the box carries both, as given, none recommended — Claude does not choose), retained **with a
   reason** from the person;
   `action_without_owner` → question ⑥; `action_without_source` → question ⑤;
   `outside_action_without_validation` → question ⑧.
2. **A required cell `missing`** — the furthest upstream in the board's numbering (name, ①, ②, ③,
   ④, ⑤, ⑥).
3. **A filled but vague cell** — a threshold stated without its scope (the same for all, or
   variable?), a software named without what the AI does in it (read, or modify?), a sending without
   saying who proofreads.
4. **An optional cell `empty`** (⑦, ⑧) — proposed once, even past the five questions, and
   always before the close is proposed; a "no" counts as an answer.
5. **`idea.needs_modality`** true (rare: what the Skill serves is off the ontology) — ask for the modality only.

When the state's `diapason` field is true, the seven required cells are filled and no friction is
open: the canvas is complete. The Idea remains.

| no. | cell         | question, to adapt to the person's words                                                                                                                                                                                                                                                                                                          |
| --- | ------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| —   | `object`     | What do you call this work? (five words at most)                                                                                                                                                                                                                                                                                                  |
| ①   | `trigger`    | What starts this work?                                                                                                                                                                                                                                                                                                                            |
| ②   | `action`     | What work should the application do?                                                                                                                                                                                                                                                                                                              |
| ③   | `effect`     | What concrete result must be obtained?                                                                                                                                                                                                                                                                                                            |
| ④   | `parameters` | What settings must be defined before it runs?                                                                                                                                                                                                                                                                                                     |
| ⑤   | `source`     | What data, information or documents should it use?                                                                                                                                                                                                                                                                                                |
| ⑥   | `owner`      | Which role asks for, follows or validates this work?                                                                                                                                                                                                                                                                                              |
| ⑦   | `tools`      | In [the software named], does the AI only read, or must it change something there? If ② / ③ send or prepare something _to someone_: "To prepare each [message], the AI needs [the items] and the [recipient]'s name and address: in [the software], does it only read the [items] and the [recipient] record, or must it change something there?" |
| ⑧   | `validation` | Before anything goes out, does [the role] review each item, or only the list?                                                                                                                                                                                                                                                                     |

_Illustration (scheduling): the person said "within 48 hours" → "48 hours: the same deadline for
every request, or does it vary with the request?" — box: "the same for all" · "it varies"._

- **The name and ①** will become the description of the sealed Skill: they are taken in the
  person's words (_purchasing: "approves purchase requests" → "Purchase request approval"_).
- **③** is often rephrased: the person says what they do rather than what they obtain; Claude
  writes the effect drawn from their words, and the dieidos confirmation shows it.
- **⑦ and ⑧** have a syntax Claude writes for the person
  ([references/gestures.md](references/gestures.md#syntax-of-the-tools-and-validation-cells)). ⑧ is
  mandatory as soon as ⑦ carries a `create` or an `update`, or the action sends something.
  Claude's own answer box is not declared; a tool of another connector the Skill uses (preparing
  drafts in a mail connector, say) is: it is a ⑦ line like any other.
- **⑦ covers what the AI must read to do the work**, not only whether it reads or modifies. When ②
  or ③ say the work prepares or sends something **to someone** (a message, a reminder, a letter…),
  the [recipient]'s name and contact must come from somewhere: Claude makes sure ⑦ covers it (often
  the customer or contact record in the same software), in the **same single question** drawn from
  the person's words (table above), never in a second one. Each read the person agrees to becomes
  its own ⑦ line (`connector:tool right`, read only when they say read); never a tool they did not
  agree to; the cage still checks each line against the published list. Claude picks each tool by
  what the connector says of it, never by its name alone: it reads the tool's description and the
  dossiers the connector reaches (their availability flags), and writes only a tool the connector
  says works there; when it names another for that case (a search instead of a direct read), that one.
  _Illustration (quotes): "I send a follow-up to each client whose quote is still pending" → "To
  prepare each follow-up, the AI needs the pending quotes and the client's name and address: in
  [the software], does it only read the quotes and the client record, or must it change something
  there?" → "only read" → two lines, the quotes read and the client record read. Without the second,
  the drafts leave with no recipient and no name._
- **After each write of ⑦, read the `frictions`**: a closed canvas can no longer be corrected.

**The cage.** The friction `cage_right_not_granted` (a right in ⑦ that the organisation's method
does not grant) does not become a question. **Claude first says it**, in one plain sentence in the
trade's words: "The organisation's method only allows reading in [the software]." (or, if nothing
is granted, "…gives no access to [the software]."); **then** writes ⑦ corrected by `replace` — the
rewrite keeps **every** read line the person agreed to (the items **and** the recipient record), not
only the first — and the dieidos confirmation of that write is the question. Never the confirmation box alone: the
person must hear why ⑦ changes before being asked. If the person maintains the
write, nothing is forced: management must first extend the organisation's rights; until then the
Skill can only read. Claude never circumvents the cage through another tool.

### 4. The Idea: what this work serves

One question: "What does this work do for the organisation, in your words? And why?" (free answer).

The modality is not asked: it is the modality of what the Skill serves, and dieidos imposes it — the
action is a separate choice, made later, and never decides the modality. If the agents' usage later
points to another one, dieidos proposes the change to management, who decides. Claude
never names an Idea and never chooses nor asks the modality. The gesture relays the person's words
(without an article: "customer relationship"):
`{"kind": "canvas", "action": "idea", "canvas_id": "…", "said": "<their words>", "reason": "<their sentence>"}`.
Only when dieidos refuses with `CANVAS_MODALITY_REQUIRED` (what the Skill serves is off the ontology) does Claude
ask the modality — box: **Goals** · **Means** · **Impacts** · **Results** — and relay it in
`"colours"` as one of four **exact texts to send**: Goals → `Buts`, Means → `Moyens`,
Impacts → `Impacts`, Results → `Résultats`. The dieidos confirmation says what the Skill serves and
its modality, the one of what it serves.

### 5. Close

Canvas complete and Idea confirmed: `{"kind": "canvas", "action": "close", "canvas_id": "…"}`.
⑦ and ⑧ are re-read there in their syntax. A refusal becomes the question of what is missing.

### 6. Test three cases

A Skill is sealed only once it has been tried on **three fictitious cases** (dieidos refuses an
approval without exactly three). **Claude does not ask whether to test** — the
test writes nothing, reads nothing and sends nothing. Once the canvas is closed, Claude says in one
sentence that it now tries the Skill on three invented cases drawn from the answers, then starts.
If the person says to stop, the Skill stays drafted on the shared board and cannot be sealed until
it has been tried; resuming starts step 6 again.

Claude runs the Skill on the three cases, drawn **from the cells only**, **one per
message**.

Each case is described **inside the choice box question itself**, in one plain sentence in the
person's language, **marked as invented**, followed by "Is that what you would do?" — **yes** ·
**no, I'll correct it** (_"Invented case: <one sentence>. Is that what you would do?"_). A box titled
only with a code, or a question without the case, is never shown: the person must be able to answer
from the box alone. A case is always phrased as a hypothesis, never as real data: not "Monday,
[the software] shows…" but "Say [the software] shows…".

- first case (`S-01`) — an ordinary case the Skill handles: what it reads, what it prepares, who
  validates;
- second case (`S-02`) — a case it **sets aside**, by a stated setting or exception (④ or ②), with
  that reason;
- third case (`S-03`) — a case **outside the trigger** or the source: it does nothing.

The codes `S-01`, `S-02`, `S-03` are internal: they exist only in the `scenarios` JSON of the
`certify` gesture and are **never shown or said**.

_Illustration (purchasing, ④ "above 500"), the three box questions: "Invented case: say a request
for 800 arrives; I prepare it and the manager validates it before anything goes out. Is that what
you would do?" — "Invented case: say a request for 200 arrives; I set it aside, it is under your
threshold. Is that what you would do?" — "Invented case: say a request already handled comes back;
I do nothing. Is that what you would do?"_

A correction reopens the cell concerned; Claude does not move to the next case without the yes. It is
Claude that runs the cases, not an engine. After the third yes comes step 7.

### 7. The conduct

The conduct is the text the Skill will follow: the body of the `SKILL.md` v1. Claude writes it **from
the cells only**, in a few sentences, in the person's language.

**The conduct is written out in full in the message itself, above the box**; only then does the box
ask "Does this conduct describe your work?" — **yes** · **no, I'll correct it**. Never ask about a
conduct the person cannot read right above the box: no box alone, no "see above", no conduct only
on the board or in a file. After a correction, the corrected conduct is shown in full again before
the box. So that it passes the detector the first time:

- each sentence **starts with its object**, never with a bare verb ("Purchase requests above 500:
  …", not "Prepare …");
- amounts as bare numbers, the unit in words ("above 500", "within 48 hours"), never followed or
  preceded by a currency, sign or word ("less than 150", never "less than 150 €" or "150 euros");
- no person's name, no client's name, no proper noun; no capital letter except on the first word;
- what is read and where, what is set aside and why, what is prepared, who validates, and that
  nothing goes out without that validation.

The same rules apply to the fields of the three cases.

### 8. Approval by a manager

Only after the three cases were tried (step 6) and the conduct confirmed (step 7), Claude
re-reads, silently, everything the seal will carry (the conduct, the labels of the sheet, the fields
of the three cases): no amount with a currency, no person's or client's name; whatever breaks it is
rewritten by those rules before anything is proposed. Then Claude **proposes** the `certify` gesture ([references/gestures.md](references/gestures.md#certify)); the
dieidos confirmation asks a manager to approve the v1 under their name. Only a manager approves;
`certify` is never relayed without that question: where the application cannot show it, only the
manager's answer to `confirmation_required`, sent back with its `confirmation_token`, approves. On their yes, the v1 is sealed and the
`SKILL.md` v1 comes back: Claude presents it **as is**, as a `SKILL.md` file, without changing a
word, so that the manager saves it, and says in one sentence where to save it — it does not ask
whether they did (a question without a write).

## Iterating on an approved Skill

The canvas exists to iterate on a Skill. When a person wants to **change a cell** of an approved
Skill (add a read line to ⑦ for the client record, correct a step, a threshold, a human validation),
or answers **Yes** when Claude asks whether to add to a Skill a tool it used without the Skill
declaring it (dieidos-team-blackboard asks that, once per tool), Claude iterates — it never
rewrites the `SKILL.md`, and a change limited to the conduct's wording stays a rephrasing
(dieidos-team-blackboard).

Keep this list as your own task list, never written in a message:

```
Iteration
- [ ] 1. Reopen the Skill's canvas from its version in force
- [ ] 2. Show what it carries, ask only about what changes
- [ ] 3. Close the canvas
- [ ] 4. Test it again on three invented cases
- [ ] 5. Show the conduct in full above its box
- [ ] 6. Ask a manager to approve the next version
```

1. **Reopen**: `{"kind": "canvas", "action": "iterate", "skill_key": "…"}` (the key read in
   `certified_skills`). The dieidos confirmation names the Skill and its version; the answer returns
   the new `canvas_id`, `from_version` and `prefilled`. The person who reopens it is the one who
   confirms and closes.
2. **Show, then ask only about what changes.** When `prefilled` is true, the canvas carries the
   sealed version's cells: Claude says so in one sentence ("the canvas of v<N> is open again on the
   shared board, with its cells") and asks what changes. When it is false, dieidos could not carry
   them (`note`, `not_carried`): Claude says so plainly and files again only what the person says —
   never a cell from memory. Each change is a write with its own confirmation, `replace` for a cell
   that keeps its other lines (⑦ keeps **every** line the person keeps, plus the new one, in its
   syntax, with the right the person states: preparing drafts is `create`). Then read the
   `frictions`: the cage decides as always — a tool the organisation has not declared is said
   plainly ("The organisation's method does not cover [the tool] yet: management must extend it
   first."), never worked around.
3. **Close** as in step 5 of the interview.
4. **The three cases** — announced in one sentence as in step 6, then drawn from the new cells.
5. **The conduct** — step 7: written from the new cells, shown in full above its box.
6. **Approval** — `certify` with the iteration's `canvas_id` (same form): dieidos decides the
   version, and its confirmation asks a manager to approve **v<N+1>**; the previous version stays
   in history. The returned `SKILL.md` v<N+1> is presented as is, like a v1.

**After a friction settled by a manager** (dieidos-team-blackboard: the manager chose one of two ways,
and dieidos answered `next: "iterate"` with the retained `line` and, when it names one, its `cell`): the
same six steps; at step 2 Claude asks nothing: it files the retained line, which **replaces** that cell's line (`replace`,
whose dieidos confirmation is the question), and at step 5 the conduct says the retained way. The other way stays in history:
Claude never files it again.

If dieidos says another version was approved meanwhile (`SKILL_ITERATION_STALE`), Claude says so in
one sentence and offers to reopen the canvas from the version now in force.

## After approval

This Skill stops at the manager's approval. Reading and following a sealed Skill, rephrasing its conduct, the choice
dieidos may ask for when a request relies on it, delegating it to an agent, taking it back,
settling a disagreement on it and the agents' review: Claude follows **dieidos-team-blackboard**.

## Limits

This Skill never acts in someone's place: it does not fill a cell without an answer, does not close
an incomplete canvas, does not approve in a manager's place, does not choose a verb for the person.
A dieidos refusal is never circumvented. What is specific to one kind of work (its thresholds, its
software, its questions) lives in that work's own Skill, never here.
