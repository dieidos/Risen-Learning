"""examples/har_trail.py, the full run of hello_dts_har: a day's checks are recomputed from the published files alone,
without the service; a changed piece is refused; a sealed lesson is read as the service keeps it. No dataset needed."""
import no_real_keychain  # noqa: F401,I001 — first: no test reaches the real secure store
import hashlib
import json


from examples import har_trail


def folder_with_days(tmp_path, days):
    """A published `train/y_train.txt` of 10 windows, and the school's pieces for `days` (lines, said)."""
    (tmp_path / "train").mkdir()
    (tmp_path / "train" / "y_train.txt").write_text("1\n1\n2\n2\n3\n4\n5\n6\n6\n6")
    out = tmp_path / "out"; (out / "pieces").mkdir(parents=True)
    summary = []
    for n, (lines, said) in enumerate(days, 1):
        data = json.dumps({"day": n - 1, "lines": lines, "said": said}, separators=(",", ":")).encode()
        (out / "pieces" / f"day_{n:03d}.json").write_bytes(data)
        summary.append({"day_number": n, "file": f"day_{n:03d}.json", "sha256": hashlib.sha256(data).hexdigest()})
    (out / "pieces.json").write_text(json.dumps(summary))
    return tmp_path, out


def test_a_day_is_checked_against_the_published_labels(tmp_path):
    folder, out = folder_with_days(tmp_path, [([0, 1, 2, 3, 4], [1, None, 2, 2, 3]),     # all said are right
                                              ([5, 6, 7, 8, 9], [4, 5, 1, None, None])])  # one of three is wrong
    got = har_trail.checks(folder, out)
    assert got == {1: [True, True, True, True, True], 2: [True, True, False, True]}
    assert [har_trail.outcome(h) for h in got.values()] == [1, -1]
    assert har_trail.confidence(got[2]) == 0.75


def test_the_second_producer_is_refused_by_the_checks(tmp_path):
    folder, out = folder_with_days(tmp_path, [([0, 1, 2, 3, 4], [1, 1, 2, 2, 3])])
    (held,) = har_trail.checks(folder, out, altered=True).values()
    assert held == [False, True, True, True, True, False]   # its first activity, then its fingerprint
    assert har_trail.outcome(held) == -1


def test_a_changed_piece_falls_on_its_fingerprint(tmp_path):
    folder, out = folder_with_days(tmp_path, [([0, 1, 2, 3, 4], [1, 1, 2, 2, 3])])
    (out / "pieces" / "day_001.json").write_bytes(b'{"day":0,"lines":[0,1,2,3,4],"said":[1,1,2,2,3]} ')
    (held,) = har_trail.checks(folder, out).values()
    assert held[-1] is False and har_trail.outcome(held) == -1


def test_a_sealed_lesson_is_read_as_the_service_keeps_it():
    assert har_trail.same([[0.8], 0, -1.0], 0.8, 0, -1)          # a confidence kept as a 32-bit float
    assert har_trail.same([[1.0], 3, 1.0], 1.0, 3, 1)            # the erratum of rank 2
    assert not har_trail.same([[0.8], 0, 1.0], 0.8, 0, -1)
    assert not har_trail.same([[0.8, 0.1], 0, -1.0], 0.8, 0, -1)
