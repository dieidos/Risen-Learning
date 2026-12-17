"""Isolate tests from the system credential store, the user profile and local services.

Import this module first, including in scripts run directly without pytest. Direct execution skips
conftest.py. The import order is checked by test_no_real_keychain.py. The SDK does not import this module.
"""

import os
import sys
import tempfile
import types

os.environ["DIEIDOS_DESKTOP_CONFIG"] = os.path.join(tempfile.gettempdir(), "risen-learning-tests-no-post", "desktop.json")
os.environ["RISEN_LEARNING_LANES"] = tempfile.mkdtemp(prefix="risen-learning-tests-lanes-")
# and every program a test starts, which reads a kept sign-in itself (`use_map`, `map.simulate()`): no secure store at all
os.environ["PYTHON_KEYRING_BACKEND"] = "keyring.backends.fail.Keyring"


def fake_keyring(store: dict | None):
    """A `keyring` module: `store` is the secure store; None, a machine without one."""
    mod = types.ModuleType("keyring")
    backends, fail = types.ModuleType("keyring.backends"), types.ModuleType("keyring.backends.fail")

    class Keyring:  # the « no secure store » backend
        pass

    fail.Keyring = Keyring
    backends.fail = fail
    mod.backends = backends
    system = type("WinVaultKeyring", (), {"__module__": "keyring.backends.Windows"})  # a secure store's backend
    mod.get_keyring = lambda: Keyring() if store is None else system()
    mod.get_password = lambda s, a: (store or {}).get((s, a))
    mod.set_password = lambda s, a, v: store.__setitem__((s, a), v)
    mod.delete_password = lambda s, a: store.pop((s, a))
    sys.modules.update({"keyring": mod, "keyring.backends": backends, "keyring.backends.fail": fail})


fake_keyring({})


def signed_client(token, endpoint=None, **options):
    """Supply a test credential to the test transport without a real sign-in."""
    from risen_learning import Client
    client = Client(endpoint=endpoint, **options)
    client._t.access_token = token
    return client
