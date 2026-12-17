"""The secure store loads without asking WMI (essai DS,: `Client.login` froze 162 s on a machine where WMI hangs).

Nothing here touches a keychain: only `platform`, while `kept_sign_in._without_wmi` holds it."""

import no_real_keychain  # noqa: F401,I001 — first: no test reaches the real secure store
import platform
import sys
import time

import pytest

from risen_learning import kept_sign_in


@pytest.mark.skipif(not hasattr(platform, "_wmi_query"), reason="this Python does not ask WMI")
def test_wmi_is_not_asked_while_the_keychain_loads_and_is_given_back_after():
    before = platform._wmi_query
    with kept_sign_in._without_wmi():
        with pytest.raises(OSError):
            platform._wmi_query("OS", "Version")
    assert platform._wmi_query is before


@pytest.mark.skipif(sys.platform != "win32", reason="Windows only")
def test_without_wmi_platform_still_says_windows_at_once():
    def hangs(*_a, **_k):  # the machine of the trial: WMI never answers
        time.sleep(60)

    real = platform._wmi_query
    platform._wmi_query = hangs
    try:
        started = time.monotonic()
        with kept_sign_in._without_wmi():
            release = platform.win32_ver()[0]
        assert time.monotonic() - started < 5
        assert release
    finally:
        platform._wmi_query = real


def test_a_python_without_wmi_is_left_as_it_is(monkeypatch):
    monkeypatch.delattr(platform, "_wmi_query", raising=False)
    with kept_sign_in._without_wmi():
        assert not hasattr(platform, "_wmi_query")
