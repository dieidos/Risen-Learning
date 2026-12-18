"""Your turn: your own evaluation, kept on a trail. A 1-NN on Fisher's irises, each flower held out once; one line for
each of 15 flowers, read back as a table, sealed, and its receipt checked. Run from `python/`: `python examples/your_turn.py`.
The table comes as a pandas DataFrame: `pip install "risen-learning[arrow]" pandas`.
"""

try:
    from examples import iris_data  # the published iris.csv, under its sha256
except ImportError:
    import iris_data  # run as a script: its own folder is on the path, the installed SDK comes first
from risen_learning import Client

flowers = iris_data.measures()[::10]                         # 15 flowers: one call each
rl = Client.login(session="your-turn")
results = rl.trail("1nn-iris")

for i, (cm, species) in enumerate(flowers):
    others = flowers[:i] + flowers[i + 1:]
    nearest = min(others, key=lambda o: sum((a - b) ** 2 for a, b in zip(o[0], cm)))
    results.write(outcome=1 if nearest[1] == species else -1, confidence=1.0)

df = results.read().to_pandas()                              # rank, outcome, confidence, rectifies
print(df)
print("Correct:", df.outcome.eq(1).sum(), "of", len(df))
print("Signed mean:", df.outcome.mean())
# results.read().to_csv("your_turn.csv")                    # without pandas: the same columns, in a file
print(results.read(omissions=range(5)))                      # « what if » the first five were missing: nothing written
receipt = results.decide()["receipt"]
print("receipt holds:", results.decide(receipt=receipt)["verified"])
results.forget()                                             # the trail's file goes from this machine
