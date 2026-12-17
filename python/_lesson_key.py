"""The tests' signed lessons (`school/4-lessons-signed`, -): RFC 8032 § 7.1 TEST 1, a published test
key, never the service's and never pinned. A stand-in engine signs its lessons with it; a test that crosses the
public client replaces the pinned keys in this process alone, through the one private point.

Test-only, and no dependency: Ed25519 signing as RFC 8032 § 5.1 writes it, in plain Python (slow, never constant-time:
for a published test key only). The SDK never signs; it verifies through its Rust core.
"""
from __future__ import annotations

import no_real_keychain  # noqa: F401,I001 — first: no test reaches the real secure store
import hashlib
import struct

from risen_learning import held_lanes

TEST_KID = 1
TEST_PUBLIC_HEX = "d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a"
_SEED = bytes.fromhex("9d61b19deffd5a60ba844af492ec2cc44449c5697b326919703bac031cae7f60")
_CONTRACT = b"school/4-lessons-signed"

# ── Ed25519 (RFC 8032 § 5.1), extended coordinates ──────────────────────────────────────────────────────────────────
_P = 2**255 - 19
_L = 2**252 + 27742317777372353535851937790883648493
_D = -121665 * pow(121666, _P - 2, _P) % _P
_GY = 4 * pow(5, _P - 2, _P) % _P


def _x_of(y: int, sign: int) -> int:
    xx = (y * y - 1) * pow(_D * y * y + 1, _P - 2, _P) % _P
    x = pow(xx, (_P + 3) // 8, _P)
    if (x * x - xx) % _P:
        x = x * pow(2, (_P - 1) // 4, _P) % _P
    return _P - x if x & 1 != sign else x


_G = (_x_of(_GY, 0), _GY, 1, _x_of(_GY, 0) * _GY % _P)


def _add(a, b):
    x1, y1, z1, t1 = a
    x2, y2, z2, t2 = b
    aa, bb = (y1 - x1) * (y2 - x2) % _P, (y1 + x1) * (y2 + x2) % _P
    cc, dd = t1 * 2 * _D * t2 % _P, z1 * 2 * z2 % _P
    e, f, g, h = bb - aa, dd - cc, dd + cc, bb + aa
    return (e * f % _P, g * h % _P, f * g % _P, e * h % _P)


def _times(s: int, point=_G):
    out = (0, 1, 1, 0)
    while s:
        if s & 1:
            out = _add(out, point)
        point, s = _add(point, point), s >> 1
    return out


def _encoded(point) -> bytes:
    x, y, z, _ = point
    zi = pow(z, _P - 2, _P)
    x, y = x * zi % _P, y * zi % _P
    return (y | ((x & 1) << 255)).to_bytes(32, "little")


def _sign(seed: bytes, message: bytes) -> bytes:
    h = hashlib.sha512(seed).digest()
    a = int.from_bytes(h[:32], "little") & ((1 << 254) - 8) | (1 << 254)
    public = _encoded(_times(a))
    r = int.from_bytes(hashlib.sha512(h[32:] + message).digest(), "little") % _L
    big_r = _encoded(_times(r))
    k = int.from_bytes(hashlib.sha512(big_r + public + message).digest(), "little") % _L
    return big_r + ((r + k * a) % _L).to_bytes(32, "little")


def public_of(seed: bytes = _SEED) -> bytes:
    h = hashlib.sha512(seed).digest()
    return _encoded(_times(int.from_bytes(h[:32], "little") & ((1 << 254) - 8) | (1 << 254)))


# ── the tests' lessons ──────────────────────────────────────────────────────────────────────────────────────────────


def binding(trail: str = "t-school") -> bytes:
    """A school's binding as the engine derives it: one per person, space and trail."""
    lv = b"".join(struct.pack(">I", len(x)) + x for x in (b"p-test", b"s-test", trail.encode()))
    return hashlib.sha256(b"v4-school-binding" + lv).digest()


def signed_lesson(rank: int, clear: bytes = b"a lesson, in clear", bound: bytes | None = None, kid: int = TEST_KID) -> bytes:
    """A lesson of `rank`, signed by the test key: `DSL4` ‖ kid ‖ rank ‖ binding ‖ len ‖ clear ‖ signature."""
    body = b"DSL4" + bytes([kid]) + rank.to_bytes(8, "big") + (bound or binding()) + struct.pack(">I", len(clear)) + clear
    return body + _sign(_SEED, b"v4-school-lesson" + struct.pack(">I", len(_CONTRACT)) + _CONTRACT + body)


def use_test_lesson_key() -> None:
    """The test key in place of the pinned list, in this process; `restore_pinned_lesson_keys` gives it back."""
    held_lanes._LESSON_KEYS_FOR_TESTS = [(TEST_KID, TEST_PUBLIC_HEX)]


def restore_pinned_lesson_keys() -> None:
    held_lanes._LESSON_KEYS_FOR_TESTS = None
