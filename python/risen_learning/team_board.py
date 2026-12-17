"""The team's Board, the second level: the committed Map, the Choices, the thread, the held calls, the
outbox the plugin reads.

Split from `ideas.py`: `ideas.py` keeps the probes (`use_idea`, `result`,
`Session`) and re-exports everything here. The words a developer writes are `use_idea`, `use_choice` and `use_map`
(`choice.py`, `mapping.py`); a `Board` is opened by hand only to name the team, who calls, or the team's door.
"""

from __future__ import annotations

import inspect
import json
import os
import pathlib
import secrets
import subprocess

from . import code as _code
from . import probe
from .ideas import Held, Idea, Session, _observer, _open, _session, result, use_idea  # noqa: F401
from .refusals import NO_CALLER, StaleMap, for_whom

#: A salt comes with a clone: read as untrusted, at most this many bytes (it is 65). Owner-only (0600) on Unix; on
#: Windows the folder's rights apply.
SALT_BYTES = 1024
#: What stays on this machine, never committed: the last run, the outbox, the trials' labels and ranks.
#: The nature of the Choice `use_choice("…")` opens (`choice.py`).
_RAISED_HAND = "raised_hand"
LOCAL_ONLY = ("last-run.json", "outbox.json", "trials.json", "findings.json", "verdicts.json")
# a Choice's words, a Choice, what the Map drew, a result's thread (board_words.py)
from .board_words import _ID, _NATURE_SAYS, _PLAIN, _POINT, Choice, Drawn, Thread  # noqa: F401


class Board(Session):
    """The team's Board: a session that knows the team's committed Map, and the team's door.

    `team` names the team's Board. `root` is the repository: its `.risen-learning/` folder holds the salt (made once;
    commit it with your code, so the whole team has the same fingerprints) and the committed Map.

    **The held call.** `use_choice(function)` is a safety: the function, called from the
    outside, runs only for a caller the team has let in. The Board reads, at the team's door, the point of the « first
    caller » Choice of this function and this caller (`who=`); the door answers `{"ideas": {"6": {"open": true}}, …}`.
    The call runs only when every Idea returned is `open`. Anything else holds it: no Idea, a closed one, an error, a
    silent door, a rate limit, no `who=`. A held call leaves a passage (cancelled), so that its « first caller » Choice
    opens, reaches the Wall by the plugin, and is decided there, by a person who is not its author. `door` is a
    `Client` (its `request`), or any function from a request to its answer.

    **The precedents.** When the Board opens, it reads at the same door the points of the raised hands it knows (the
    committed Map's, the outbox's), once, and keeps the answers in memory only: `open` for every Idea,
    a person said yes; one closed, a person said no; nothing, an error or no door: Silence, and nothing is refused.

    `outbox()` gives the open Choices as the plugin posts them (`contribution`), and `save_outbox()` writes them to
    `.risen-learning/outbox.json`, for the AI tool to read: by default without a name, only nature and point
    (`names=True` puts this screen's names in the words; the person sees them before saying yes).
    """

    def __init__(self, team: str, *, root=".", code=None, who=None, by: str = "developer",
                 revision: str | None = None, change: str | None = None, observe=True, door=None):
        self._door = door.request if hasattr(door, "request") else door
        self._admitted: dict[str, "str | None"] = {}  # point -> None when open, the reason when held: for this run
        self._precedents: "dict[str, str] | None" = None  # point -> "yes" or "no": read once, in memory only
        self.team = team
        self.dir = pathlib.Path(root) / ".risen-learning"
        codes = [code] if isinstance(code, (str, os.PathLike)) else list(code or [root])
        self._code_roots = [os.path.join(os.path.realpath(c), "") for c in codes]
        self._placed: set[str] = set()
        self._code_names: "dict | None" = None  # token -> key of every function of the code, once its index is read
        self._source_names: "dict | None" = None  # token -> key read from the Python source, when nothing else names it
        self._unread: list[str] = []
        self._unknown_doors: list[str] = []  # named in .risen-learning/doors, absent from the code read
        self.observed = False
        self._observing = observe  # measured on: observing costs a quarter more a probed call
        super().__init__(self._salt(), who=who, by=by, revision=revision, change=change)
        self._revision = revision
        known = self.dir / "map.json"
        try:
            self._known = known.read_text(encoding="utf-8") if known.exists() else None
        except UnicodeDecodeError:
            raise ValueError("MAP_MALFORMED") from None
        self._check_lines()

    def _check_lines(self) -> None:
        """the committed Map's lines (`map.aimer`) are what its facts say, and every one is Dieidos. A file touched
        by hand is refused by its name: `FILE_REFUSED`, the Language's refusal, or `MAP_LINES_EDITED`."""
        lines = self.dir / "map.aimer"
        if self._known is None or not lines.exists():
            return
        refused = probe._core().map_file_refusal(self._known, lines.read_bytes())
        if refused == "MAP_LINES_EDITED":
            self._stale(lines)
        elif refused:
            raise ValueError(f"{lines}: {refused}")

    def _stale(self, lines) -> None:
        raise StaleMap(lines)

    def __enter__(self) -> "Board":
        super().__enter__()
        self._read_precedents()
        if self._observing:
            _observer.start(self)
            self.observed = self.observed or _observer.observing()
        return self

    def __exit__(self, *exc) -> None:
        _observer.stop(self)
        if self.passages():
            self._keep_run()  # the trial closes with the run: what `risen-learning map` replays
        super().__exit__(*exc)

    def _place(self, idea: Idea) -> None:
        """Where an Idea's function lies in the code: what tells a renamed Idea from a new one."""
        if idea.key in self._placed:
            return
        self._placed.add(idea.key)
        fn = inspect.unwrap(idea.goal)
        if (code := getattr(fn, "__code__", None)) is None:
            return
        place = _code.key(code.co_filename, getattr(fn, "__qualname__", code.co_name), self._code_roots)
        if place is not None:
            with self._lock:
                self._ledger.place(idea.key, place)

    def code_unread(self) -> "list[str]":
        """What of the code could not be read, when the Map expects it (doors named, or a committed Map that read
        code): then nothing can be said new. Empty when all was read, or when no code is expected."""
        self._read_code()
        expected = (self.dir / _code.DOORS).exists() or (self._known is not None and '"code"' in self._known)
        return list(self._unread) if expected else []

    def _read_code(self) -> None:
        """The repositories' indexes, once for this Board."""
        if self._code_names is None:
            with self._lock:
                self._code_names, self._unread = _code.read(self._ledger, self._code_roots)
                self._unknown_doors = _code.doors(self._ledger, self.dir)

    def name(self, token: str) -> str:
        key = (self._code_names or {}).get(token) if token not in self._names else None
        if key:
            return key.rsplit(":", 1)[-1].rsplit(".", 1)[-1]
        said = super().name(token)
        if said != token:
            return said
        # neither run here nor indexed: the Python source, read without running it, for this screen only
        if self._source_names is None:
            self._source_names = {self._ledger.idea(k): k for k in _code.python_keys(self.dir.parent, self._code_roots)}
        key = self._source_names.get(token)
        return key.rsplit(":", 1)[-1].rsplit(".", 1)[-1] if key else token

    def _salt(self) -> str:
        path = self.dir / "salt"
        inside = path.resolve().is_relative_to(self.dir.parent.resolve())
        if self.dir.is_symlink() or path.is_symlink() or not inside:
            raise OSError(f"{path}: a link, refused (the salt is read and written in the repository only)")
        if path.exists():
            data = _code.read_bounded(path, SALT_BYTES)
            if data is None:
                raise OSError(f"{path}: not a file of at most {SALT_BYTES} bytes, refused")
            return data.decode("utf-8", errors="replace").strip()
        self.dir.mkdir(parents=True, exist_ok=True)
        salt = secrets.token_hex(32)
        with os.fdopen(os.open(path, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600), "w", encoding="utf-8") as f:
            f.write(salt + "\n")
        return salt

    def _selection(self, only, without) -> "str | None":
        """The trials a Map is made of: labels, or probed functions standing for the trials they ran in."""
        if only is None and without is None:
            return None
        passages = None

        def labels(what) -> list:
            nonlocal passages
            out = []
            for item in what if isinstance(what, (list, tuple, set, frozenset)) else [what]:
                if passages is None:
                    passages = self.passages()
                if isinstance(item, str) and any(p.get("trial") == item for p in passages):
                    out.append(item)  # a trial's label
                    continue
                # a probed function, or its key (`module.function`, at the terminal): the trials it ran in
                token = self.idea(item if isinstance(item, str) else use_idea(item).key)
                ran = [p for p in passages if p["idea"] == token]
                if isinstance(item, str) and not ran:  # a probed function's short name, as in TypeScript and Rust
                    ran = [p for p in passages if self.name(p["idea"]) == item]
                if isinstance(item, str) and not ran:
                    out.append(item)  # a label no trial carries: it selects nothing
                    continue
                out += [p["trial"] for p in ran if "trial" in p]
            return sorted(set(out))

        return json.dumps({"with": None if only is None else labels(only),
                           "without": [] if without is None else labels(without)})

    def _facts_json(self, selection: "str | None" = None) -> str:
        self._read_code()
        with self._lock:
            return self._ledger.facts_json(self._revision, selection)

    def _choices(self, *, change: str | None = None, only=None, without=None) -> list[Choice]:
        """What this run shows that the committed Map does not know: the findings of the three rules, then what is
        new. `only=`, `without=`: of some trials only."""
        selection = self._selection(only, without)
        self._read_code()
        with self._lock:
            raw = json.loads(self._ledger.choices_json(self._known, self._revision, selection))
            passages = json.loads(self._ledger.to_json())
        out = [Choice(c["id"], c["nature"], c["point"], tuple(c["subject"]), tuple(c["thread"]), c["trial"],
                      c["since"] or (None if self._known is None else "the committed Map"), c.get("replay"), self.name)
               for c in raw]
        if change is not None:
            out = [c for c in out if any(passages[i - 1].get("change") == change for i in c.thread)]
        return out

    def _draw(self, *, focus=None, at: str | None = None, level: str | None = None, change: str | None = None, only=None,
              without=None, title: "str | None" = None):
        """The Map now, as `use_map(...)` reads it: lines, facts and Choices. `focus=` an Idea: the thread of its last result instead; with `level=`,
        the Map around this Idea only. `level=` `"module"` (by default) or `"function"`: down to each function nothing
        reaches. `at=` a revision: the Map as it was committed there, read back; nothing runs.
        `change=`: only the Choices this change opened. `only=`, `without=` (`map.what_if`): the Map of some trials
        only — trial labels, or probed functions standing for the trials they ran in; nothing is written."""
        if level not in (None, "module", "function"):
            raise ValueError(f"level: \"module\" or \"function\", not {level!r}")
        if at is not None:
            return self._map_at(at, level or "module")
        facts = self._facts_json(self._selection(only, without))
        if focus is not None and level is None and not json.loads(facts).get("graph"):
            # no graph run (nothing observed): the thread of its last result, by the fingerprints
            idea = use_idea(focus)
            last = idea.result
            if last is None:
                raise LookupError(f"{idea.key}: no passage in this session")
            with self._lock:
                tree = json.loads(self._ledger.thread_json(last["id"]))
            return Thread(tree, self.name)
        choices = self._choices(change=change, only=only, without=without)
        lines, facts = probe._core().lines(facts), json.loads(facts)
        if focus is not None:
            facts, choices = self._around(self.idea(use_idea(focus).key), facts, choices)
            lines = probe._core().lines(json.dumps(facts))
        return Drawn(self, facts, lines, choices, level or "module", title=title)

    @staticmethod
    def _around(token: str, facts: dict, choices: list) -> "tuple[dict, list]":
        """Of the Map, what touches one function: everything run that leads to it, up to the entry, and
        everything it leads to, down to the end, in the Map's order; its flows, its module, its Choices."""
        code = facts.get("code") or {}
        around = json.loads(probe._core().around(json.dumps(facts), token))
        near = {token, *around["upstream"], *around["downstream"]}
        if not facts.get("graph"):  # nothing observed: the flows that touch it, one step
            near |= {t for f in facts["flows"] if token in f[:2] for t in f[:2]}
        inside = lambda edge: edge[0] in near and edge[1] in near  # noqa: E731
        near_facts = {**facts, "flows": [f for f in facts["flows"] if inside(f)],
                      "graph": [g for g in facts.get("graph", []) if inside(g)],
                      "ideas": {t: n for t, n in facts["ideas"].items() if t in near},
                      "modules": {f: d for f, d in facts["modules"].items() if d == token},
                      "cycles": [c for c in around["cycles"] if near & set(c)],
                      "upstream": around["upstream"], "downstream": around["downstream"]}
        if code:
            near_facts["code"] = {**code, "unreached": [], "deduced": [f for f in code.get("deduced", []) if token in f]}
        return near_facts, [c for c in choices if token in c.subject]

    def _map_at(self, revision: str, depth: str) -> Drawn:
        """The Map committed at a revision: git gives the file, nothing runs."""
        if revision.startswith("-"):
            raise LookupError(f"no Map committed at {revision}")
        read = subprocess.run(["git", "show", f"{revision}:./map.json"], cwd=self.dir, capture_output=True, check=False)
        if read.returncode:
            raise LookupError(f"no Map committed at {revision}")
        facts = read.stdout.decode("utf-8")
        self._read_code()  # for the names of what is still in the code
        return Drawn(self, json.loads(facts), probe._core().lines(facts), [], depth, revision)


    def _read_precedents(self) -> None:
        """The decided points of the raised hands this Board knows, read once at the door."""
        if self._precedents is not None:
            return
        self._precedents = {}
        if self._door is None:
            return
        points = set(json.loads(self._ledger.hand_points(self._known)))
        outbox = self.dir / "outbox.json"
        if outbox.is_file():
            try:
                posted = json.loads(outbox.read_text(encoding="utf-8"))
                points |= {c["choice"]["point"] for c in posted if c["choice"]["nature"] == "raised_hand"}
            except (ValueError, KeyError, TypeError):
                pass  # an outbox touched by hand: its points are not read, and nothing is refused
        for point in sorted(points):
            try:
                answer = self._door({"type": "read", "point": point})
            except Exception:  # no network, a silent door: Silence
                continue
            ideas = answer.get("ideas") if isinstance(answer, dict) else None
            if not isinstance(ideas, dict) or not ideas:
                continue
            opened = [isinstance(v, dict) and v.get("open") for v in ideas.values()]
            if any(o is False for o in opened):
                self._precedents[point] = "no"
            elif all(o is True for o in opened):
                self._precedents[point] = "yes"

    def _precedent(self, point: str) -> "str | None":
        self._read_precedents()
        return self._precedents.get(point)

    def _admit(self, idea: "Idea", tree) -> None:
        """A held function (`use_choice(function)`): let the call run, or hold it (a cancelled passage, then `Held`)."""
        who = self._caller()
        if who is None:
            reason = NO_CALLER
        else:
            with self._lock:
                point = self._ledger.caller_point(idea.key, who)
            if point not in self._admitted:
                self._admitted[point] = self._read_point(point)
            reason = self._admitted[point]
        if reason is None:
            return
        passage = self._enter(idea.key, tree, None)  # the « first caller » Choice opens from it
        self._leave(passage, "cancelled")
        raise Held(f"held: {self.name(self.idea(idea.key))} does not run{for_whom(who)}: {reason}")

    def _read_point(self, point: str) -> "str | None":
        """None when every Idea of the point is open; the reason otherwise. Closed by default."""
        if self._door is None:
            return "no approval service (door=)"
        try:
            answer = self._door({"type": "read", "point": point})
        except Exception as e:  # an error, a silent door, a rate limit: closed
            return f"the approval service did not answer ({getattr(e, 'code', type(e).__name__)})"
        ideas = answer.get("ideas") if isinstance(answer, dict) else None
        if not isinstance(ideas, dict) or not ideas:
            return "nobody has let this caller in yet"
        closed = sorted(i for i, v in ideas.items() if not (isinstance(v, dict) and v.get("open") is True))
        return None if not closed else f"not open under Idea {', '.join(closed)}"


    def _ranks(self) -> dict:
        path = self.dir / "trials.json"
        return json.loads(path.read_text(encoding="utf-8")) if path.exists() else {}

    def outbox(self, *, names: bool = False) -> list[dict]:
        """The open Choices as the plugin posts them: `{"content": …, "choice": {"id", "nature", "point", "trial",
        "trial_end"?}}`. A trial's rank is the UTC millisecond its first Choice leaves, kept in
        `.risen-learning/trials.json`, and always greater than the ranks before it; the last Choice of each trial says
        `trial_end`. The trial's label never leaves; nor does any name unless `names=True`."""
        import time

        ranks = self._ranks()
        choices = [c for c in self._choices() if c.replay is None]  # the findings of the rules are the agent's (164)
        for label in dict.fromkeys(c.trial or "" for c in choices):
            if label not in ranks:
                ranks[label] = max([int(time.time() * 1000), *[r + 1 for r in ranks.values()]])
        out = []
        for i, c in enumerate(choices):
            label = c.trial or ""
            last = all((d.trial or "") != label for d in choices[i + 1:])
            words = str(c) if names else f"{_PLAIN[c.nature]} (point {c.point})"
            choice = {"id": c.id, "nature": c.nature, "point": c.point, "trial": ranks[label]}
            if last:
                choice["trial_end"] = True
            out.append({"content": words, "choice": choice})
        self._pending_ranks = ranks
        return out

    def save_outbox(self, *, names: bool = False) -> pathlib.Path:
        """Writes the open Choices, ready for the plugin, to `.risen-learning/outbox.json`, and keeps the trials'
        ranks in `.risen-learning/trials.json`. The AI tool reads the outbox and asks the person, Choice by Choice."""
        out = self.outbox(names=names)
        self.dir.mkdir(parents=True, exist_ok=True)
        _ignore_local(self.dir)  # the outbox and the trials' labels stay on this machine
        (self.dir / "trials.json").write_text(json.dumps(self._pending_ranks, indent=1, sort_keys=True) + "\n",
                                              encoding="utf-8")
        path = self.dir / "outbox.json"
        out += self._hands_kept(path, out)
        path.write_text(json.dumps(out, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
        return path

    def _hands_kept(self, path: pathlib.Path, out: list) -> list:
        """The Choices an earlier run put in the outbox that only a person settles, in the AI tool: a raised hand, a new
        caller. `map --save` settles neither. They stay until a person did: a raised hand once its
        precedent is read AND the committed Map holds it, which reads it from then on (after a yes, a run that
        does not raise it again must not make the next « no » Silence); a new caller once the door lets it in."""
        try:
            before = json.loads(path.read_text(encoding="utf-8")) if path.is_file() else []
            committed = set(json.loads(self._ledger.hand_points(self._known)))
            ids = {e["choice"]["id"] for e in out}

            def settled(choice: dict) -> bool:
                point = choice["point"]
                if choice["nature"] == _RAISED_HAND:
                    return point in (self._precedents or {}) and point in committed
                return point in self._admitted and self._admitted[point] is None

            kept = [self._plain_entry(e) for e in before]
            return [e for e in kept if e is not None and e["choice"]["id"] not in ids and not settled(e["choice"])]
        except (ValueError, KeyError, TypeError, AttributeError):
            return []  # an outbox touched by hand: written anew

    @staticmethod
    def _plain_entry(entry) -> "dict | None":
        """An entry of an earlier outbox, made again from the fields expected alone, its words in the plain form (verdict
        51, C1): never a word an outbox written with names held, nor any field added by hand. None when a field is
        missing or of another form: that entry is not kept (rule 7)."""
        c = entry.get("choice") if isinstance(entry, dict) else None
        if not isinstance(c, dict):
            return None
        cid, nature, point, trial, end = c.get("id"), c.get("nature"), c.get("point"), c.get("trial"), c.get("trial_end")
        if not (isinstance(cid, str) and _ID.match(cid) and nature in (_RAISED_HAND, "first_caller")
                and isinstance(point, str) and _POINT.match(point)
                and type(trial) is int and trial >= 0 and end in (None, True)):
            return None
        choice = {"id": cid, "nature": nature, "point": point, "trial": trial, **({"trial_end": True} if end else {})}
        return {"content": f"{_PLAIN[nature]} (point {point})", "choice": choice}

    def _keep_run(self) -> "pathlib.Path | None":
        """The ledger of this run, kept on this machine for `risen-learning map anticipate`: fingerprints
        and shapes, trial labels and the codes given as `who=`; never a value. Ignored by git, never committed. The
        Choices it opened go to `.risen-learning/outbox.json` at the same time, without a name: the AI tool reads them
        there, and a person decides them with the plugin."""
        if not self.dir.is_dir():
            return None
        _ignore_local(self.dir)
        path = self.dir / "last-run.json"
        with self._lock:
            path.write_text(self._ledger.to_json(), encoding="utf-8")
            # each trial's verdict by its rank in the run, and nothing else: no label, no message, no duration;
            # replaced at each run
            passages = self.passages()
            order = list(dict.fromkeys(p["trial"] for p in passages if p.get("trial") is not None))
            ranks = [[n, self._won(t, passages)] for n, t in enumerate(order, 1)]
            (self.dir / "verdicts.json").write_text(json.dumps(ranks) + "\n", encoding="utf-8")
        self.save_outbox()  # the Choices this run opened, ready for the plugin: never a name
        return path

    def _save_map(self) -> pathlib.Path:
        """What is seen now becomes known: writes the committed Map's two files (`risen-learning map --save`, the one
        way). Commit them with the code."""
        self._read_code()
        with self._lock:
            facts = self._ledger.committed_json(self._known, self._revision)
        self.dir.mkdir(parents=True, exist_ok=True)
        (self.dir / "map.json").write_text(facts, encoding="utf-8")
        (self.dir / "map.aimer").write_bytes(probe._core().map_file(facts))
        # Mark only findings present in this successful save. A bypass exits before this point.
        path = self.dir / "findings.json"
        if path.is_file() and not path.is_symlink():
            ids = {c.id for c in self._choices() if c.replay}
            try:
                rows = json.loads(path.read_text(encoding="utf-8"))
                if isinstance(rows, list) and all(isinstance(row, dict) for row in rows):
                    for row in rows:
                        if row.get("id") in ids:
                            row["accepted"] = True
                    path.write_text(json.dumps(rows, indent=1, sort_keys=True) + "\n", encoding="utf-8")
            except (OSError, ValueError, TypeError):
                pass  # A missing local history must not undo the committed Map.
        self._known = facts
        return self.dir


def _ignore_local(folder: pathlib.Path) -> None:
    """`.risen-learning/.gitignore` names what stays on this machine; a line missing from an existing one is added."""
    ignore = folder / ".gitignore"
    kept = ignore.read_text(encoding="utf-8").splitlines() if ignore.exists() else []
    missing = [name for name in LOCAL_ONLY if name not in kept]
    if missing:
        ignore.write_text("".join(f"{line}\n" for line in [*kept, *missing]), encoding="utf-8")
