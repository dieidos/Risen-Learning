"""Hello, data scientist world, on Iris: create an iris. Fisher's 150 flowers teach a school, a flower you make up
asks it, and what it answered is kept as your evaluation results: written, read, checked, corrected, signed.

    python hello_dts_iris.py   through https://ai.dieidos.io: you sign in with Google or Microsoft

The measure on held-out flowers is in DATA-SCIENTISTS.md; the plates, `python examples/draw_iris.py`.
"""

from . import door_steps as base
import secrets
import sys

from .examples import iris_data
from risen_learning import Ask, Client, Moment, RisenLearningError, School


def main() -> int:
    if sys.argv[1:2] == ["--draw"]:
        from .examples import draw_iris
        measures = sys.argv[2:]
        if not measures or measures[0] in ("-o", "--out"):
            measures = ["--sepal-of", "100", "--petal-of", "0", *measures]
        return draw_iris.main(["created", *measures])
    if base.receipt_handoff("iris"):
        return 0
    flowers = iris_data.measures()
    created = flowers[100][0][:2] + flowers[0][0][2:]
    if sys.argv[1:2] == ["--ask"]:
        import argparse
        parser = argparse.ArgumentParser(description="Ask the online school about four measurements in cm.")
        parser.add_argument("--ask", nargs=4, type=float, required=True)
        created = parser.parse_args().ask
        for i, value in enumerate(created):
            axis = [cm[i] for cm, _ in flowers]
            if not min(axis) <= value <= max(axis):
                parser.error(f"Measurement {i + 1} must be between {min(axis)} and {max(axis)} cm.")
    elif len(sys.argv) > 1 and sys.argv[1:] != ["--handoff", "agent-a"]:
        print("Use --draw for an offline drawing or --ask with four measurements for a prediction.", file=sys.stderr)
        return 2
    print("Hello, data scientist world, on Iris")
    print("Bonus: draw your iris offline with python -m risen_learning.hello.iris --draw")
    print("Through https://ai.dieidos.io, to the engine. You sign in with Google or Microsoft.")
    print("Sent with every call: your sign-in, the session number, the SDK's name and version, and your network")
    print("address, as any connection carries. Sent by this script: the four measures' names once, then numbers: the")
    print("measures of Fisher's public iris dataset; your outcomes and confidences. No species name.")
    if sys.argv[1:2] == ["--ask"]:
        print("The engine also receives the four scaled measurements you supplied.")
    print("It costs 0 credits; it makes at most 24 calls.")
    try:
        rl = Client.login(session="iris")
    except Exception as e:  # a refused or failed sign-in, or no secure store: said by name, never a fallback
        print(f"  ✘ sign-in\n      {getattr(e, 'code', None) or type(e).__name__}: {e}")
        return 1
    steps = 0

    def passed(message):
        nonlocal steps
        steps += 1
        print(f"  ✔ {message}")

    run = secrets.token_hex(3)   # this run's trails: a second run never finds the first one's results

    # The school: the four measures are the traits, the species the Actions 1, 2, 3.
    to_traits, to_cm = iris_data.scale(flowers)     # the measures, scaled to [0, 1]
    seat, allowed, reward, origin = 0, (1, 2, 3), 1.0, "lived"
    school, results = rl.trail(f"iris-{run}"), rl.trail(f"iris-answers-{run}")
    try:
        school.write(outcome=School(axes=iris_data.AXES, actions=allowed))
        school.write(outcome=[Moment(seat, to_traits(cm), species, allowed, reward, origin) for cm, species in flowers])

        (advice,) = school.deliberate(acts=[Ask(seat, to_traits(created), allowed)])
        print(f"    {to_cm(to_traits(created))} cm: {advice or 'Silence'} (the engine's advice)")
        if sys.argv[1:2] == ["--ask"]:
            passed("ask about your iris: a species, or silence")
        else:
            passed("create an iris, the sepal of flower 100 and the petal of flower 0: a species, or silence")

        # Your evaluation results: one line per answer, checked against the published species.
        asked = [0, 50, 100]   # one flower of each species
        answers = school.deliberate(acts=[Ask(seat, to_traits(flowers[i][0]), allowed) for i in asked])
        checked = [0 if a is None else (1 if a == flowers[i][1] else -1) for a, i in zip(answers, asked)]
        for outcome in checked:
            results.write(outcome=outcome, confidence=1.0)
        three = results.read().fingerprint
        results.write(outcome=1, confidence=0.5)   # flower 120: « right, I think », not checked yet
        print(f"    answers {[a or 'Silence' for a in answers]}, species {[flowers[i][1] for i in asked]} (the engine's advice)")
        passed("write(outcome, confidence): each answer checked against the flower's species, then the person's guess")

        before = results.read()
        supposed = results.read(hypothesis=[1], omissions=[3])   # without the guess, and with one more right answer
        assert supposed.acts == before.acts and results.read().fingerprint == before.fingerprint   # nothing written
        passed("read(hypothesis, omissions): « what if » the guess were left out and one more answer right; nothing written")

        assert results.deliberate(fingerprint=before.fingerprint, acts=before.acts) == "confronted"
        assert results.deliberate(fingerprint=three, acts=3) == "confronted"
        passed("deliberate(fingerprint, acts): this fingerprint is the results', now and at their first three acts")

        (answer,) = school.deliberate(acts=[Ask(seat, to_traits(flowers[120][0]), allowed)])
        guess = 0 if answer is None else (1 if answer == flowers[120][1] else -1)
        corrected = results.decide(erratum=(3, guess))   # the guess, now checked: written beside it, never erased
        assert corrected.rectified == [3] and results.read().to_dicts()[3]["outcome"] == 1
        passed("decide(erratum=(rank, outcome)): the guess, checked, rectified by a sealed act; it stays written")

        receipt = results.decide()["receipt"]
        assert results.decide(receipt=receipt)["verified"] is True
        assert results.decide(receipt={**receipt, "tolerance": 0.5})["verified"] is False
        base.share_receipt("iris", receipt)
        passed("decide() then decide(receipt=…): the results sealed; their receipt holds, an altered copy does not")

        try:   # a malformed gesture is refused by name, before anything is sent
            results.write(outcome=2)
        except RisenLearningError as e:
            passed(f"write(outcome=2) refused before anything is sent: {e.code}")
        else:
            print("  ✘ write(outcome=2) was not refused")
            return 1
    except RisenLearningError as e:   # the door or the engine refused, or did not answer: said by name
        print(f"  ✘ stopped here\n      {e}")
        return 1
    finally:   # this run's trails leave this machine, whatever happened
        try:
            school.forget()
        finally:
            results.forget()
    print(f"\n{steps} steps, all held. At most 24 calls, 0 credits.")
    print("Each trail of this run was forgotten on this machine; the engine keeps nothing.")
    print("Your turn: python/examples/your_turn.py, your own evaluation kept on a trail.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
