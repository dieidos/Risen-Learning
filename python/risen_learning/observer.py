"""The observer of the calls around the probes: `sys.monitoring`, process-wide, while a Board
observes. Moved out of ideas.py on, at its 500-line limit; ideas.py builds the one `_observer`."""

from __future__ import annotations

import contextvars
import os
import sys

from . import code as _code

_OWN = os.path.join(os.path.realpath(os.path.dirname(__file__)), "")  # the probes' own code, never under probes


class _Observer:
    """The calls around the probes, process-wide, while at least one Board observes (Python 3.12 or later)."""

    NAME = "risen-learning"

    def __init__(self, run: contextvars.ContextVar):
        self._run = run  # ideas.py's run of a probed function
        self.boards: list = []  # Boards only: `Board.start` is the one caller of `start`
        self.tool = None
        self.keys: dict = {}  # code object -> its key, or None when it is not observed

    @staticmethod
    def available() -> bool:
        return hasattr(sys, "monitoring")

    def start(self, board) -> None:
        if not self.available():
            return
        self.boards.append(board)
        if self.tool is not None:
            return
        mon = sys.monitoring
        for tool in (3, 4):  # the ids no tool of Python claims (0 debugger, 1 coverage, 2 profiler, 5 optimizer)
            if mon.get_tool(tool) is None:
                mon.use_tool_id(tool, self.NAME)
                self.tool = tool
                break
        else:
            return  # every tool id is taken: nothing observed, and the Map says so
        mon.register_callback(self.tool, mon.events.PY_START, self._start)
        mon.set_events(self.tool, mon.events.PY_START)

    def stop(self, board) -> None:
        if board in self.boards:
            self.boards.remove(board)
        if not self.boards and self.tool is not None:
            mon = sys.monitoring
            mon.set_events(self.tool, 0)
            mon.register_callback(self.tool, mon.events.PY_START, None)
            mon.free_tool_id(self.tool)
            self.tool, self.keys = None, {}

    def observing(self) -> bool:
        return self.tool is not None

    def _key(self, code, roots) -> "str | None":
        name = code.co_name
        if name.startswith("<") and name != "<lambda>":
            return None  # a module, a comprehension, a generator expression: not a function of the code
        if code.co_filename.startswith("<"):
            return None  # `<frozen ntpath>`, `<string>`: no file, and `realpath` would put it in the repository
        try:
            path = os.path.realpath(code.co_filename)
        except (TypeError, ValueError):
            return None
        if path.startswith(_OWN):
            return None  # the probes' own code is never the code under probes
        return _code.key(path, getattr(code, "co_qualname", name), roots)

    def _start(self, code, offset):
        run = self._run.get()
        if run is None or run.second or code is run.goal:
            return None
        board = run.session
        if board not in self.boards:
            return None
        if code not in self.keys:
            self.keys[code] = self._key(code, board._code_roots)
        key = self.keys[code]
        if key is None:
            return None
        caller = self._caller(sys._getframe(1).f_back, run.goal, board)
        if (caller, key) not in run.edges:
            run.edges.add((caller, key))
            run.reached.add(key)
            board._observe_call(run.passage, caller, key)
        return None

    #: How far up a call is looked for its caller: past it, the probed function itself is said to have called.
    DEPTH = 64

    def _caller(self, frame, goal, board) -> "str | None":
        """Who called the function that starts: the nearest frame above it that is a function of the code. The probed
        function itself is `None`; so is a caller farther than `DEPTH`."""
        for _ in range(self.DEPTH):
            if frame is None or frame.f_code is goal:
                return None
            code = frame.f_code
            if code not in self.keys:
                self.keys[code] = self._key(code, board._code_roots)
            if self.keys[code] is not None:
                return self.keys[code]
            frame = frame.f_back
        return None

    #: How many callers the climb keeps, from the probe up to the entry of the program.
    CLIMB = 256

    def climb(self, frame, board) -> list:
        """The real call stack above a probe that starts: the functions of the code, the nearest
        first, up to the entry of the program. The probes' own frames, the standard library and what is outside the
        repositories are not functions of the code, and are passed."""
        keys: list = []
        while frame is not None and len(keys) < self.CLIMB:
            code = frame.f_code
            if code not in self.keys:
                self.keys[code] = self._key(code, board._code_roots)
            key = self.keys[code]
            if key is not None and (not keys or keys[-1] != key):
                keys.append(key)
            frame = frame.f_back
        return keys
