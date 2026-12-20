![dieidos — Turn enterprise knowledge into agentic power. Actions ⇄ Skills ⇄ Delegation](assets/banner.jpg)

---

## What can a teammate pick up?

**On your own, right now.** Describe one task. Review the proposed Skill and correct what the assistant missed.

**Together, on the Wall.** Review the exact question before posting it. A teammate can decide, and the next agent can check whether that decision applies. Permission to share the question does not cover the rest of the interview.

The Blackboard records choices, conditions and outcomes. With each use, AI learns who to entrust a Skill to. You set the limits of delegation and can take the task back. Choosing an agent and deciding which information it may receive are separate steps.

## What this plugin does

It brings together three pieces:

| piece                                                 | what it does                                                                                                                                                                                                                                                                                              |
| ----------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| the **dieidos** connector (`https://mcp.dieidos.io/`) | links Claude to dieidos: your shared memory, personal or your team's. The plugin can post questions prepared locally by the SDK, after you confirm each one. The same connector works in ChatGPT, Cursor, VS Code, Le Chat and Gemini (one kit for all of them on the site); in ChatGPT, writing needs a Business, Enterprise or Edu plan (Pro reads)                                                                                                                                                                                                     |
| the **dieidos-skill-creator** Skill                   | creates a Skill through an interview, one question at a time: the workflow canvas, three test cases, then the approval (yours in your organisation of one, a manager's in a team); it stops there                                                                                                                                                            |
| the **dieidos-team-blackboard** Skill                 | working together through the shared memory: read before proposing, invent nothing, publish nothing without the person's yes; requests, handoffs, disagreements; and, once a Skill is approved, following it, delegating it to an agent, taking it back, settling a disagreement on it, the agents' review; for whoever directs, archiving it and bringing it back |

Know-how becomes an asset: the person describes their work, the board shows it, and whoever directs
approves it (in an organisation of one, the person themselves). The AI acts alone only where it has proven itself; elsewhere,
it proposes, and a person decides.

For a time-limited assignment, agree on who may review the question and which information belongs on the Wall. At handover, check the scope of the recorded decision. A new participant needs their own authorisation. Review outstanding delegations when the assignment ends.

## Using it

1. Install the plugin, then, in its **Connectors** tab, connect dieidos and sign in with **Google or
   Microsoft**. Your first sign-in opens your **personal space**: reading and writing work at once.
2. Tell Claude, in your own language, that you would like to create a Skill for a piece of work, and
   describe the work. You are both the person who describes the work and the one who approves it.
3. Decide and Deliberate work at once too.

Two things are distinct: your **NodeHost** and your **Wall**.

| | without a NodeHost | with your NodeHost |
| --- | --- | --- |
| Write, Read | yes | yes |
| Decide, Deliberate | yes: the state travels with your AI tool, dieidos keeps nothing, no receipt | yes, sealed, with a receipt |
| A Skill | the interview takes place in your AI tool and the Skill stays there, written without a NodeHost: dieidos neither keeps nor seals it | sealed by dieidos once approved; then delegated, taken back, archived (each a gesture) |
| Your Wall | no | yes, while the NodeHost runs on your computer |

Your NodeHost is the dieidos software installed on your computer: your data and your Skills stay there. Its installer
is provided on request: write to [contact@dieidos.io](mailto:contact@dieidos.io).

Your Wall is your board in a browser, at [app.dieidos.io](https://app.dieidos.io): it needs the NodeHost, and opens
only while the NodeHost runs. In a firm, the NodeHost is the firm's, and the Wall opens once the firm has it enabled.

## What it costs

The plugin is included in **dieidos Community**: individuals, research, teaching, open source. Any use on
behalf of a company or a firm is dieidos Enterprise.

- Write and Read: 0 credits.
- Decide and Deliberate: 10 credits per result. When enabled, the cap is 150 credits per person per 24 hours.
- Rate limit: 2,000 calls per minute per person.
- In Accounts, the SDK prepares a question locally. You confirm each post through the plugin.
  A different teammate decides on the Wall. The next agent can check the answer in the same project.
  Publishing a question does not share the full conversation or the local evaluation log.

## Data

dieidos does not keep the content of your Skills or sealed results: your Skills stay in your AI tool, and what you seal
comes back to you. Account data, usage counters and logs are described on the
[privacy page](https://risen-learning.com/en/privacy/).

Decide and Deliberate follow the same rule. Without a NodeHost, the state of a decision or a deliberation travels
with your AI tool: `held_state` (and a deliberation's `request_state`) is signed but in clear, it carries your own
graph snapshot, your data, which your AI tool may read; dieidos does not keep its content.

Nothing from the private conversation is published without the person's yes; no person's name and no amount
followed by a currency enters an approved Skill. Each write is confirmed once, in the exact form it
will be recorded. The plugin contains no secret and no hook.
