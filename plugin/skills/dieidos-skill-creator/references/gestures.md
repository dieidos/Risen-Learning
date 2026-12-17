# The interview gestures, in their exact form

Every gesture goes through **`blackboard.decide`**, with the conversation's `session_id` and a
`proposal` field that carries it. Reading asks nothing; each write brings up **the dieidos
confirmation** (the question dieidos asks the person in the native question tool, in its own
words): nothing is written without the person's yes.

The JSON below is **exact text to reproduce**: keys and fixed values are never translated.

The gestures that come after a manager's approval (delegating, taking back, settling a
disagreement, the agents' review) are in the **dieidos-team-blackboard** Skill.

## Contents

- [The table of gestures](#the-table-of-gestures)
- [Writing a cell](#writing-a-cell)
- [Syntax of the tools and validation cells](#syntax-of-the-tools-and-validation-cells)
- [Certify](#certify)
- [When the application cannot show the confirmation](#when-the-application-cannot-show-the-confirmation)

## The table of gestures

| gesture                                       | `proposal`                                                                                                                                                                     | who plays it                        |
| --------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ----------------------------------- |
| open the canvas                               | `{"kind": "canvas", "action": "open"}`                                                                                                                                         | the person conducting the interview |
| reopen an approved Skill's canvas (iteration) | `{"kind": "canvas", "action": "iterate", "skill_key": "…"}` — the answer: `canvas_id`, `from_version`, `prefilled` (and `note`, `not_carried` when cells could not be carried) | the person conducting the iteration |
| read the state                                | `{"kind": "canvas", "action": "state", "canvas_id": "…"}`                                                                                                                      | everyone, without confirmation      |
| answer a cell                                 | `{"kind": "canvas", "action": "answer", "canvas_id": "…", "cell": "…", "label": "…"}`                                                                                          | the person                          |
| answer several cells from one description (2 to 9 labels, ONE confirmation) | `{"kind": "canvas", "action": "answers", "canvas_id": "…", "answers": [{"cell": "…", "label": "…"}, …]}` — the answer lists each cell's `status` (`done`, or `refused` with its `reason`) | the person |
| replace a cell                                | `{"kind": "canvas", "action": "replace", "canvas_id": "…", "cell": "…", "labels": […]}`                                                                                        | the person                          |
| retain a label                                | `{"kind": "canvas", "action": "retain", "canvas_id": "…", "cell": "…", "label": "…", "reason": "…"}`                                                                           | the account that opened the canvas  |
| the Idea                                      | `{"kind": "canvas", "action": "idea", "canvas_id": "…", "said": "…", "colours": ["…"], "reason": "…"}`                                                                         | the account that opened the canvas  |
| close                                         | `{"kind": "canvas", "action": "close", "canvas_id": "…"}`                                                                                                                      | the account that opened the canvas  |
| approve (certify)                             | see [Certify](#certify) — the same form for an iteration's canvas: dieidos seals the next version                                                                              | a manager                           |

- `colours`: exactly `Buts`, `Moyens`, `Impacts` or `Résultats` (Goals, Means, Impacts, Results),
  whatever the language of the conversation; any other word is ignored.
- `reason` of a canvas (`retain`, `idea`): **a sentence from the person**, naming no one.

## Writing a cell

- Multi-label cells — `action`, `source`, `effect` (at least one), `parameters`, `tools`,
  `validation` (optional): `answer` **adds** a label, one per idea (_onboarding:_ "check the new
  hire's documents", "except for short contracts"); a duplicate counts only once.
- Single cells — `object`, `trigger`, `owner`: a new `answer` replaces the old one; `replace`
  accepts only one label.
- `replace` replaces the person's whole list for the cell; an empty list erases it.
- **Several labels from one description go in ONE `answers` gesture**: dieidos shows them
  all in one confirmation, each cell with its exact label. A label the core refuses comes back
  `refused` by its cell (the others are written): correct it silently and send that one `answer`.
- The board lights up the written cell within two seconds at most.

## Syntax of the tools and validation cells

**⑦ `tools`** — one line per right: `connector:tool right`, in lowercase, right among `create`,
`read`, `update`. Reading a calendar **and** preparing a draft in it make two lines (_scheduling:_
`outlook:calendar_view read`, `outlook:draft_create create`).

- A read right is enough when the person says "read"; never a right they did not ask for, nor a
  tool that finalises, sends or deletes.
- When the work prepares or sends something to someone, the recipient's record is a read too: one
  line for the items, one for the record (_quotes:_ the pending quotes `… read` and the client
  record `… read`), each only if the person agreed to it. A `replace` of ⑦ (after the cage) keeps
  all these read lines.
- Only tools the organisation has declared: each line is checked against its published tool list
  (its connectors' tools, plus the tools outside them it declared, such as drafts in a mail
  connector), as soon as it is written, then at approval.
- Claude's own answer box is not declared; a tool of another connector the Skill uses (drafts
  prepared in a mail connector, say) is, like any other line — and if the Skill used it without
  declaring it, adding it is an iteration (`iterate`, then this syntax).

**⑧ `validation`** — one line per human intervention: `role:object right`, right among `create`,
`read`, `update`, `delete`; identifiers in English, lowercase, digits, hyphens or underscores.
_Illustrations:_ `manager:purchase-request update` (purchasing), `assistant:welcome-mail create`
(reception), `partner:quote-list read` (quotes).

- The role is the one the person named (often the one in ⑥), translated into the base vocabulary:
  `manager`, `director`, `assistant`, `owner`, `partner`, `account-manager`…
- Never a first name, never a role the person did not say.

A line outside these forms is shown on the board as is but refused at closing: it is never written
that way.

## Certify

_Illustration (purchasing):_

```json
{
  "kind": "certify",
  "skill_key": "purchase-requests",
  "canvas_id": "…",
  "conduct": "…",
  "scenarios": [
    { "items": [{ "case": "S-01", "amount": 800, "processed": false }] },
    { "items": [{ "case": "S-02", "amount": 200, "processed": false }] },
    { "items": [{ "case": "S-03", "amount": 900, "processed": true }] }
  ]
}
```

- `skill_key`: lowercase, digits and hyphens, 3 to 64 characters, no `--`, no "claude" or
  "anthropic"; drawn from the name of the work, in the person's words.
- `conduct`: the re-read conduct — mandatory.
- `scenarios`: exactly three objects, in the order S-01, S-02, S-03; the case code in the first
  object of `items` (these codes live only here, never shown or said to the person); whole numbers, no currency symbol; no client's or person's name.
- `human_time_minutes` (optional): a whole number of minutes.

A wrong form is refused before any question; Claude corrects it silently and proposes again.

**An iteration** is certified with the same gesture, naming the iteration's `canvas_id` and the
Skill's existing `skill_key`: dieidos seals version N+1 (its confirmation says which), and the
previous version stays in history. A canvas opened with `open` cannot seal over an existing
`skill_key`.

## When the application cannot show the confirmation

Some applications do not display the dieidos confirmation. dieidos then writes nothing and returns
the question for Claude to put, in two steps:

1. **`confirmation_required`** — `question` (the exact words), `choices` (each with its `label` and
   the `answer` to send back) and `confirmation_token`. Claude asks `question` **word for word** in
   its choice box, with the `label`s as the choices; it never answers it itself and never
   pre-fills it.
2. Claude calls `blackboard.decide` again with **the same `proposal`** and
   `"elicitation_result"` = the chosen `answer` plus the token:

```json
{ "approve": true, "confirmation_token": "…" }
```

When several writes are waiting for their confirmation at once (several labels filed together),
their questions may be grouped in one multi-question box, only if each keeps its own exact
`question` and `choices`; each answer then goes back with its own `proposal` and its own token.

The token holds for ten minutes and for one answer. If the person closes the box, Claude calls
nothing; a refused or expired token means the question is asked again (the same `proposal`
without `elicitation_result`).

**Where the conversation belongs.** Before a first write, dieidos may answer
`ATTACHMENT_CHOICE_REQUIRED`: Claude asks `question` with the `companies`' names as the choices,
then that company's `topic_question` with its `topics`. For a creation, it asks `create_question`
or `new_topic_question` and passes the typed name as `new_company` or `new_topic`. Then:

```json
{ "kind": "attach", "company": "…", "topic": "…", "confirmation_token": "…" }
```
