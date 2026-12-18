"""risen-learning — the open client of Risen Learning (Apache-2.0): the Map of your code, in eight words.

    from risen_learning import use_idea, use_choice, use_map

    map = use_map()                        # the Map (this name hides Python's own `map`)
    total = use_idea(total)                # an Idea: a probe on a function, nothing to name
    use_choice("no country: which tax?")   # inside a probed function: the raised hand
    print(map.simulate())                  # duplicate, contradiction, silo; then what is new
    print(map.anticipate(without=total))   # the same without it? nothing is written
    for choice in use_choice():            # the Choices that wait: decided in the AI tool
        print(choice)

`use_idea` is the agent alone, in the code; `use_choice` the passage to cooperation; `use_map()` the Map. At the
terminal, the same words: `risen-learning map`, `map simulate`, `map anticipate`. `Board(...)`, the second level, names the
team, who calls and the team's door.

Who reads what: developers, the eight words; teams, `Board`; data scientists, `Trail` (no function to wrap); the
article's readers, `Client` and below. One import line, whatever you read.

A trail records outcomes and returns a signed receipt. The SDK carries the four trail operations over
`blackboard.write` and `blackboard.read` at https://ai.dieidos.io. Team decisions use the plugin separately.

    from risen_learning import Client
    client = Client.login()
    trail = client.trail("my-evaluation")
    trail.write(outcome=1)
    receipt = trail.decide()["receipt"]
    trail.decide(receipt=receipt)
"""

from .client import DEFAULT_ENDPOINT, TOOLS, Client, Lane, Reading, RisenLearningError, Store, Transmission, WhatIf
from .trail import PARAMETERS, Ask, Moment, School, Trail
from .ideas import Board, ChoiceRefused, Held, use_choice, use_idea, use_map
from .traces import Traces

from .async_client import AsyncClient, AsyncTrail

__all__ = [
    "AsyncClient", "AsyncTrail",
    # Developers — the eight words, and what they raise: use_map() gives map.simulate and map.anticipate; duplicate,
    # contradiction and silo are what map.simulate() finds.
    "use_idea", "use_choice", "use_map", "ChoiceRefused", "Held",
    # Teams — the second level: the team, who calls (who=, declared) and the approval service (door=).
    "Board",
    # Data scientists — a trail, twelve parameters, no function to wrap.
    "Trail", "PARAMETERS", "School", "Moment", "Ask",
    # The engine's door, as the article replays it (frozen within 0.1.x), and a firm's Traces.
    "Client", "Lane", "Store", "Reading", "WhatIf", "Transmission", "RisenLearningError", "DEFAULT_ENDPOINT", "TOOLS",
    "Traces",
]
__version__ = "0.1.2"
