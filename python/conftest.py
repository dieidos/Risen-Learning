"""The suites never reach a real post of this computer: the shared configuration they see is absent, unless
a test names its own (`test_post.py`). Nor the real secure store or `~/.risen-learning`: every test sees a stand-in
secure store and a temporary folder for the held paths."""

import os
import tempfile

os.environ["DIEIDOS_DESKTOP_CONFIG"] = os.path.join(tempfile.gettempdir(), "risen-learning-tests-no-post", "desktop.json")
# and every program a test starts, which reads a kept sign-in itself (`use_map`, `map.simulate()`): no secure store at all
os.environ["PYTHON_KEYRING_BACKEND"] = "keyring.backends.fail.Keyring"


import sys  # noqa: E402

import pytest  # noqa: E402


@pytest.fixture(autouse=True)
def _held_paths_never_real(monkeypatch, tmp_path):
    from test_held_lanes import fake_keyring

    monkeypatch.setenv("RISEN_LEARNING_LANES", str(tmp_path / "lanes"))
    for name in ("keyring", "keyring.backends", "keyring.backends.fail"):
        monkeypatch.delitem(sys.modules, name, raising=False)
    fake_keyring({})


@pytest.fixture(autouse=True)
def _browser_never_opened(monkeypatch):
    # (O6): nor this computer's browser — the system's opener of the device page opens nothing here
    from risen_learning import oauth

    monkeypatch.setattr(oauth, "_system_open", lambda url: None)


#: The Hello Worlds (a developer's two, a shop and an account service; a data scientist's) are scripts a newcomer runs,
#: named for that, not `test_*`: collected here all the same, so that the whole suite plays them.
#: The data scientist Hello Worlds are not collected: run by hand they go through the real door; the stand-in plays
#: them in `test_hello_dts_door.py`, through `stand_in_run.py`.
HELLO_WORLDS = ("hello_dev_world.py", "hello_dev_shop.py", "hello_dev_accounts.py")


def pytest_collect_file(file_path, parent):
    # a Hello World named on the command line is collected by pytest itself: once, not twice
    if file_path.name in HELLO_WORLDS and file_path.parent == parent.path and not parent.session.isinitpath(file_path):
        return pytest.Module.from_parent(parent, path=file_path)
    return None
