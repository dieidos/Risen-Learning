"""The journeys played through the real door keep the pinned lesson keys: importing any of them
sets no test key. The test key goes in place of the pinned list only in the gesture that sets the stand-ins
(`common_base.install`), never at an import.

    python test_lesson_keys_pinned_on_the_door.py
"""

import no_real_keychain  # noqa: F401,I001 — first: no test reaches the real secure store
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
#: what a journey played through the real door imports, and the stand-ins' base, imported without being installed
IMPORTED = ("door_steps", "dev_steps", "common_base", "hello_dts_iris", "hello_dts_har", "hello_dev_world",
            "hello_dev_shop", "hello_dev_accounts")

CHECK = """
import no_real_keychain, importlib, sys
for name in sys.argv[1:]:
    importlib.import_module(name)
from risen_learning import held_lanes
assert held_lanes._LESSON_KEYS_FOR_TESTS is None, "a test key replaced the pinned list at an import"
assert held_lanes._lesson_keys() == list(held_lanes._core().school_lesson_keys()), "the list read is not the pinned one"
print("pinned")
"""


def test_importing_a_door_journey_keeps_the_pinned_lesson_keys():
    out = subprocess.run([sys.executable, "-X", "utf8", "-c", CHECK, *IMPORTED], cwd=HERE, capture_output=True,
                         text=True, encoding="utf-8", timeout=300)
    assert out.returncode == 0 and out.stdout.strip().endswith("pinned"), out.stdout + out.stderr


def test_installing_the_stand_ins_alone_sets_the_test_key():
    out = subprocess.run([sys.executable, "-X", "utf8", "-c",
                          "import no_real_keychain, common_base, _lesson_key\n"
                          "from risen_learning import held_lanes\n"
                          "assert held_lanes._LESSON_KEYS_FOR_TESTS is None\n"
                          "common_base.install()\n"
                          "assert held_lanes._LESSON_KEYS_FOR_TESTS == [(_lesson_key.TEST_KID, _lesson_key.TEST_PUBLIC_HEX)]\n"
                          "print('installed')"], cwd=HERE, capture_output=True, text=True, encoding="utf-8", timeout=300)
    assert out.returncode == 0 and out.stdout.strip().endswith("installed"), out.stdout + out.stderr


if __name__ == "__main__":
    test_importing_a_door_journey_keeps_the_pinned_lesson_keys()
    test_installing_the_stand_ins_alone_sets_the_test_key()
    print("2/2 checks passed")
