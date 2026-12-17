"""The Iris data of the data scientists' Hello World: fingerprint first, refusal by name, nothing downloaded."""

import no_real_keychain  # noqa: F401,I001 — first: no test reaches the real secure store
import socket
import sys
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parent / "examples"))
import iris_data  # noqa: E402


def test_the_shipped_file_is_the_published_one():
    flowers = iris_data.load_iris()
    assert len(flowers) == 150
    assert [sum(1 for _, a in flowers if a == k) for k in (1, 2, 3)] == [50, 50, 50]
    assert all(len(t) == 4 and all(0.0 <= v <= 1.0 for v in t) for t, _ in flowers)


def test_an_altered_copy_is_refused_by_name_before_any_row_is_read(tmp_path):
    raw = iris_data.IRIS_CSV.read_bytes()
    for altered in (raw.replace(b"4.9,3.1,1.5,0.2", b"4.9,3.1,1.5,0.1", 1),   # one measure changed
                    raw.replace(b"\n", b"\r\n"),                                 # line ends changed by a checkout
                    raw.rstrip(b"\n") + b"\n"):                                  # the empty last line removed
        copy = tmp_path / "iris.csv"
        copy.write_bytes(altered)
        with pytest.raises(iris_data.IrisRefused) as refused:
            iris_data.load_iris(copy)
        assert refused.value.code == "IRIS_ALTERED"


def test_nothing_reaches_a_network(monkeypatch):
    def no_network(*args, **kwargs):
        raise AssertionError("the Iris data is read from this repository only")

    monkeypatch.setattr(socket, "create_connection", no_network)
    monkeypatch.setattr(socket.socket, "connect", no_network)
    assert len(iris_data.load_iris()) == 150


def test_the_scale_comes_back_to_the_centimetres():
    rows = iris_data.measures()
    to_traits, to_cm = iris_data.scale(rows)
    assert all(to_cm(to_traits(cm)) == cm for cm, _ in rows)
