"""har_data refuses what is not the published HAR, by name, before reading; on the real folder (HAR_DATASET), its
twelve traits per window. Without the dataset, only the refusals run."""
import no_real_keychain  # noqa: F401,I001 — first: no test reaches the real secure store
import os
from pathlib import Path

import pytest

np = pytest.importorskip("numpy")
from examples import har_data  # noqa: E402


def test_a_missing_folder_is_refused_by_name(tmp_path):
    with pytest.raises(har_data.HarRefused) as e:
        har_data.load_part(tmp_path, "test")
    assert e.value.code == "HAR_MISSING"


def test_an_altered_file_is_refused_by_name_and_nothing_is_read(tmp_path):
    for rel, (size, _) in har_data.FINGERPRINTS.items():
        if rel.startswith("test/"):
            p = tmp_path / rel
            p.parent.mkdir(parents=True, exist_ok=True)
            p.write_bytes(b"0" * size)        # the right size, not the right bytes
    with pytest.raises(har_data.HarRefused) as e:
        har_data.load_part(tmp_path, "test")
    assert e.value.code == "HAR_ALTERED"


def test_the_fingerprints_cover_both_parts_and_every_signal():
    for part in ("train", "test"):
        names = {r.split("/")[-1] for r in har_data.FINGERPRINTS if r.startswith(part + "/")}
        assert names == {f"{s}_{part}.txt" for s in har_data.SIGNALS} | {f"y_{part}.txt", f"subject_{part}.txt"}
    assert all(len(sha) == 64 for _, sha in har_data.FINGERPRINTS.values())


def test_the_traits_of_a_still_phone():
    # lying still, gravity on z: no movement, gravity pointing along z
    signals = np.zeros((1, 128, 9)); signals[..., 8] = 1.0
    t = dict(zip(har_data.TRAITS, har_data.traits_of(signals)[0]))
    assert (t["grav_x"], t["grav_y"], t["grav_z"]) == (0.0, 0.0, 1.0)
    assert t["gdir_x"] == 0.0 and t["gdir_y"] == 0.0
    assert t["acc_std_x"] == pytest.approx(np.log(1e-4))


@pytest.mark.skipif(not os.environ.get("HAR_DATASET"), reason="HAR_DATASET: the unzipped 'UCI HAR Dataset' folder")
def test_the_real_folder_gives_twelve_traits_per_window():
    person, activity, traits, part = har_data.load_har(Path(os.environ["HAR_DATASET"]))
    assert traits.shape == (10299, 12) and sorted(set(person.tolist())) == list(range(1, 31))
    assert sorted(set(activity.tolist())) == [1, 2, 3, 4, 5, 6] and (part == "test").sum() == 2947
