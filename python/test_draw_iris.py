"""The iris drawer of the data scientists' examples: to scale, one drawing per flower, only fixed text, never over a
file, nothing sent anywhere."""

import no_real_keychain  # noqa: F401,I001 — first: no test reaches the real secure store
import itertools
import re
import socket
import xml.etree.ElementTree as ET
from pathlib import Path

import pytest

from examples import draw_iris as d

SVG_NS = "{http://www.w3.org/2000/svg}"
# The words the house keeps out of every text, lower case, matched inside words too: none may appear in the drawer's
# source or in a drawing's text. Spelled backwards here, so that this file does not carry them either.
FORBIDDEN = tuple(w[::-1] for w in ("emir", "elbissopmi", "noitarénég", "noitareneg", "eitnarag", "eetnaraug",
                                    "emra", "mra", "tareneg"))


@pytest.fixture(autouse=True)
def no_network(monkeypatch):
    def refuse(*args, **kwargs):
        raise AssertionError("the drawer opened a socket")

    monkeypatch.setattr(socket, "socket", refuse)
    monkeypatch.setattr(socket, "create_connection", refuse)


def draw(*argv):
    return d.draw(d.parser().parse_args(list(argv)))


def texts(svg: str):
    root = ET.fromstring(svg.split("\n", 1)[1])
    return [t.text or "" for t in root.iter(f"{SVG_NS}text")]


def check_safe(svg: str):
    low = svg.lower()
    for bad in ("<script", "href", "@import", "@font-face", "url(http", "<foreignobject", "onload", "javascript:"):
        assert bad not in low
    assert set(re.findall(r"url\(([^)]*)\)", svg)) <= {f"#{i}" for i in re.findall(r'id="([^"]+)"', svg)}
    assert {c.lower() for c in re.findall(r"#[0-9a-fA-F]{6}\b", svg)} <= {c.lower() for c in d.PALETTE}
    for t in texts(svg):
        assert re.fullmatch(r"[A-Za-z0-9 .,:'()/×·–-]*", t), t
        for word in FORBIDDEN:
            assert word not in t.lower()
    assert "Fisher (1936)" in svg and "doi:10.24432/C56C76" in svg and "CC BY 4.0" in svg


def test_each_organ_is_drawn_to_its_measures():
    standards, falls = d.flower([7.0, 3.2, 4.7, 1.4])
    assert len(standards) == 3 and len(falls) == 3
    for o in falls:
        steps = [o.point(i / 400) for i in range(401)]
        arc = sum(((b[0] - a[0]) ** 2 + (b[1] - a[1]) ** 2) ** 0.5 for a, b in itertools.pairwise(steps))
        assert arc == pytest.approx(7.0, abs=1e-3)
        assert o.broadest() == pytest.approx(3.2, abs=1e-6)
        assert o.point(1)[1] < 0                       # falls hang
    for o in standards:
        assert o.broadest() == pytest.approx(1.4, abs=1e-6)
        assert o.point(1)[1] > 0                       # standards rise


def test_the_same_flower_is_always_the_same_drawing_and_two_flowers_differ():
    one, _ = draw("created", "6.1", "2.8", "4.7", "1.2")
    assert one == draw("created", "6.1", "2.8", "4.7", "1.2")[0]
    assert one != draw("created", "6.1", "2.8", "4.8", "1.2")[0]
    rows = d.iris_data.measures()
    ranks = range(0, 150, 7)
    tips = {tuple(round(c, 4) for o in itertools.chain(*d.flower(rows[r][0])) for c in o.point(1)) for r in ranks}
    assert len(tips) == len({tuple(rows[r][0]) for r in ranks})


def test_the_shape_follows_the_measures():
    broad = d.flower([5.0, 3.6, 1.4, 0.2])[1][0]
    slender = d.flower([7.7, 2.6, 6.9, 2.3])[1][0]
    assert abs(slender.k) > abs(broad.k)               # a slender fall droops further


def test_a_real_flower_in_its_species_colour():
    svg, name = draw("real", "50")
    check_safe(svg)
    assert name == "iris-real-50.svg"
    assert "Iris versicolor" in texts(svg) and "Fisher no. 50" in texts(svg)
    assert d.TONES["versicolor"][1] in svg


def test_a_created_flower_is_a_sketch_and_a_hand_answer_says_so():
    sketch, _ = draw("created", "--sepal-of", "100", "--petal-of", "0")
    check_safe(sketch)
    assert "drawn as a sketch, no answer given" in texts(sketch)
    for answer, caption in (("virginica", "answer given by hand: Iris virginica"),
                            ("silent", "answer given by hand: silent")):
        svg, _ = draw("created", "7.0", "3.2", "5.8", "1.4", "--answer", answer)
        check_safe(svg)
        assert caption in texts(svg)
        joined = " ".join(texts(svg)).lower()
        assert "advise" not in joined and "sdk" not in joined and "precedent" not in joined


def test_no_way_in_draws_a_result_of_a_pass():
    with pytest.raises(SystemExit):
        d.parser().parse_args(["pulled", "versicolor-50"])
    source = Path(d.__file__).read_text(encoding="utf-8")
    assert ".dev" not in source and "sys.path" not in source and "json" not in source


def test_no_forbidden_word_in_the_source():
    source = Path(d.__file__).read_text(encoding="utf-8").lower()
    for word in FORBIDDEN:
        assert word not in source, word


def test_an_existing_file_is_never_replaced(tmp_path):
    path = tmp_path / "iris.svg"
    path.write_text("keep me", encoding="utf-8")
    with pytest.raises(d.DrawingRefused) as refused:
        d.write_new(path, "<svg/>")
    assert refused.value.code == "FILE_EXISTS"
    assert d.main(["real", "0", "-o", str(path)]) == 2
    assert path.read_text(encoding="utf-8") == "keep me"
    out = tmp_path / "new.svg"
    assert d.main(["real", "0", "-o", str(out)]) == 0 and out.read_text(encoding="utf-8").startswith("<?xml")
    with pytest.raises(d.DrawingRefused) as refused:
        d.write_new(tmp_path / "iris.txt", "<svg/>")
    assert refused.value.code == "NOT_SVG"


@pytest.mark.parametrize("argv, code", [
    (("real", "150"), "RANK_OUT_OF_RANGE"),
    (("real", "-1"), "RANK_OUT_OF_RANGE"),
    (("real", *map(str, range(13))), "TOO_MANY_FLOWERS"),
    (("created", "7", "3", "nan", "1"), "MEASURE_OUT_OF_RANGE"),
    (("created", "7", "3", "-1", "1"), "MEASURE_OUT_OF_RANGE"),
    (("created", "7", "3", "5"), "FOUR_MEASURES"),
    (("created", "7", "3", "5", "1", "--sepal-of", "1", "--petal-of", "2"), "ONE_WAY_IN"),
    (("created", "7", "3", "5", "1", "--answer", "<script>"), "ANSWER_UNKNOWN"),
])
def test_a_bad_input_is_refused_by_name(argv, code):
    with pytest.raises(d.DrawingRefused) as refused:
        draw(*argv)
    assert refused.value.code == code
