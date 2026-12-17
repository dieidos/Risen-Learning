"""Under the tests alone: plays a data scientist Hello World against the stand-in door, with no network and no real
secure store.

    python stand_in_run.py hello_dts_iris.py

The stand-in is in place before the journey imports anything of its own: `no_real_keychain` first, then the stand-ins
of `common_base.py`. Every socket is held to the loopback: a journey that tried to reach a network would stop on it.
Run by hand, the Hello World never reads this file: it goes through the real door.
"""

import no_real_keychain  # noqa: F401,I001 — first: no journey reaches the real secure store
import runpy
import socket
import sys

import common_base
import door_steps

LOOPBACK = ("127.0.0.1", "::1", "localhost")
_connect = socket.socket.connect


def loopback_only(self, address):
    host = address[0] if isinstance(address, tuple) else address
    if host not in LOOPBACK:
        raise ConnectionRefusedError(f"stand-in run: {host} is not the loopback")
    return _connect(self, address)


socket.socket.connect = loopback_only
common_base.install()
door_steps.STAND_IN = True
door_steps.ASKED = common_base.ASKED   # what the stand-in door read, as the steps « on the wire » check it

if __name__ == "__main__":
    journey = sys.argv[1]
    sys.argv = sys.argv[1:]
    runpy.run_path(journey, run_name="__main__")
