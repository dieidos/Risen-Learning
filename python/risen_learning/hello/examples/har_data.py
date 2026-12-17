"""UCI HAR (Human Activity Recognition Using Smartphones), read from a folder you downloaded yourself: the
fingerprints first, then the windows.

    from har_data import load_har
    windows = load_har("path/to/UCI HAR Dataset")   # every window: (person, activity, twelve traits)

Nothing is downloaded: `data/HAR-SOURCE.md` says where the dataset is published, under which licence, and the
sha256 of each of the 22 files read here. A file with another fingerprint is refused by name (`HAR_ALTERED`), a
missing one too (`HAR_MISSING`), and nothing is read from either.

What a school is sent is only numbers. A window is 2.56 s of a phone worn at the waist (128 samples at 50 Hz). Its
twelve traits:
- where gravity points (the mean of the total acceleration on x, y and z, and its direction on x and y): the
  phone's tilt, which tells lying, sitting and standing apart;
- how much the body moves (the log of the standard deviation of the body acceleration and of the gyroscope on each
  axis, and of the acceleration's norm), which tells walking from standing still.
The activity is the school's Action number (1 walking, 2 walking upstairs, 3 walking downstairs, 4 sitting,
5 standing, 6 lying). Neither a person's number nor a window's row goes to the school.

numpy: this example needs it (pip install numpy), the SDK does not.
"""

from __future__ import annotations

import hashlib
from pathlib import Path

import numpy as np

ACTIVITIES = ("walking", "walking upstairs", "walking downstairs", "sitting", "standing", "lying")  # Actions 1..6
POSTURES = (4, 5, 6)
TRAITS = ("grav_x", "grav_y", "grav_z", "acc_std_x", "acc_std_y", "acc_std_z", "gyr_std_x", "gyr_std_y", "gyr_std_z",
          "acc_mag_std", "gdir_x", "gdir_y")
SIGNALS = ("body_acc_x", "body_acc_y", "body_acc_z", "body_gyro_x", "body_gyro_y", "body_gyro_z",
           "total_acc_x", "total_acc_y", "total_acc_z")
#: relative path -> (bytes, sha256), as data/HAR-SOURCE.md publishes them
FINGERPRINTS = {
    "train/Inertial Signals/total_acc_x_train.txt": (15071600, "41a7fe1da7b529cc6c2c3d7df97c98752bea74d7a142673dd59c7820fad3b5e6"),
    "train/Inertial Signals/total_acc_y_train.txt": (15071600, "03bd3a80c0c04bf354597ad62920158b4b6605e157d856a1aab9abb357d40c5d"),
    "train/Inertial Signals/total_acc_z_train.txt": (15071600, "5be3b593f88d49bb8f740c1c41379fc928ea8608d706594ebbba81cd800a5a33"),
    "train/Inertial Signals/body_acc_x_train.txt": (15071600, "89f7bf5e360384804439d00f463dd2f717c452c683cac6c0a09b1a191d8ce4a2"),
    "train/Inertial Signals/body_acc_y_train.txt": (15071600, "4775a586a5a1acc6706edee08c685835daea7bc1d9274e7e7e8d660fea173944"),
    "train/Inertial Signals/body_acc_z_train.txt": (15071600, "9155718981ff1331dcd2d30aee545905ffba71af9ece5a08d6dfdeeb7d2ec4fb"),
    "train/Inertial Signals/body_gyro_x_train.txt": (15071600, "423f6806f09059de3c1f443cf1d04a3c3907dc7ee17b5d296ed775b07aa6cde6"),
    "train/Inertial Signals/body_gyro_y_train.txt": (15071600, "42419d8aaefd1a319561998defb167bfa57f7e51d656b6012d5a59c0b10f5260"),
    "train/Inertial Signals/body_gyro_z_train.txt": (15071600, "05bc629faee918b0f5b99cd2e68f860c785889627ec8efeb85c29282f3963988"),
    "train/y_train.txt": (14704, "415b3357e2e2d5e70a45c781947c6bdd80e0410a579d862eedcd6bbce3c694ef"),
    "train/subject_train.txt": (20152, "66e1e2fbe9b396fa5155f531dc3348c803f503be663e2318772d49947db9153a"),
    "test/Inertial Signals/total_acc_x_test.txt": (6041350, "ea71c339c828561bc1dc6f7301a54aeb7e61e6312cb2387ebaea832ffd04203d"),
    "test/Inertial Signals/total_acc_y_test.txt": (6041350, "32692c617b40c16e020bf059a316bd6bf3a63d771f030dfc5fa4003f390b6f67"),
    "test/Inertial Signals/total_acc_z_test.txt": (6041350, "622ddf1d9532fbe340472074ef1edd1a2f58aa332682542bb36a8c03c9ba9e04"),
    "test/Inertial Signals/body_acc_x_test.txt": (6041350, "c07eb8ee8c76eafcd94b42111082700e10f4956b769fbbb0d5413c14f38774fa"),
    "test/Inertial Signals/body_acc_y_test.txt": (6041350, "0ed0057b41f6870b16a6953ef17f6d42bc5542fa304319fb6b7f424dd3380f0b"),
    "test/Inertial Signals/body_acc_z_test.txt": (6041350, "a2b58317137533bdbf2342bf301ae854c15b1168259cc7b582c2dd131e3d81d5"),
    "test/Inertial Signals/body_gyro_x_test.txt": (6041350, "fb4f27f13e4e08055043f34ed52f6d8bbe8ebce7dff9475ff92be03b3d3f607c"),
    "test/Inertial Signals/body_gyro_y_test.txt": (6041350, "d2501166b2b1f645b51f722fcf31f3aa1e9a3edae18d49322612f37b4495cb80"),
    "test/Inertial Signals/body_gyro_z_test.txt": (6041350, "90a18ce534be0dfc616cefdac9874e2ea599ae20421cd161361c2a33f40cfa5e"),
    "test/y_test.txt": (5894, "2a94cb53ca46b956c1b2aebd4a09a72badd8a8e9ea9cdfe9f31b3306a08666bb"),
    "test/subject_test.txt": (7934, "63b8c577f4a85431c06bd87f6384608c90a9f72f05c7956dd21255dc63515c07"),}


class HarRefused(ValueError):
    """The data is refused before it is read: `code` names why."""

    def __init__(self, code: str, message: str):
        super().__init__(f"{code}: {message}")
        self.code = code


def checked(folder: Path, part: str) -> dict[str, bytes]:
    """The bytes of one part's files (train or test), only if each sha256 is the published one."""
    out = {}
    for rel, (size, sha) in FINGERPRINTS.items():
        if not rel.startswith(part + "/"):
            continue
        path = Path(folder) / rel
        if not path.is_file():
            raise HarRefused("HAR_MISSING", f"{rel} is not in {folder}")
        raw = path.read_bytes()
        if len(raw) != size or hashlib.sha256(raw).hexdigest() != sha:
            raise HarRefused("HAR_ALTERED", f"{rel} is not the published file (see data/HAR-SOURCE.md)")
        out[rel] = raw
    return out


def _table(raw: bytes) -> np.ndarray:
    return np.loadtxt(raw.decode("ascii").splitlines(), ndmin=1)


def traits_of(signals: np.ndarray) -> np.ndarray:
    """The twelve traits of windows (n, 128, 9 signals in SIGNALS' order), unscaled."""
    body, gyro, total = signals[..., 0:3], signals[..., 3:6], signals[..., 6:9]
    log = lambda v: np.log(v + 1e-4)
    gravity = total.mean(1)
    direction = gravity / np.linalg.norm(gravity, axis=1, keepdims=True)
    cols = [gravity[:, 0], gravity[:, 1], gravity[:, 2]]
    cols += [log(body[..., i].std(1)) for i in range(3)] + [log(gyro[..., i].std(1)) for i in range(3)]
    cols += [log(np.linalg.norm(body, axis=-1).std(1)), direction[:, 0], direction[:, 1]]
    return np.stack(cols, 1)


def load_part(folder, part: str):
    """One part (`train` or `test`): (persons, activities, traits), in the files' order."""
    raw = checked(Path(folder), part)
    signals = np.stack([_table(raw[f"{part}/Inertial Signals/{s}_{part}.txt"]) for s in SIGNALS], -1)
    activity = _table(raw[f"{part}/y_{part}.txt"]).astype(int)
    person = _table(raw[f"{part}/subject_{part}.txt"]).astype(int)
    return person, activity, traits_of(signals)


def load_har(folder):
    """Both parts, train first: (persons, activities, traits, part) with part 'train' or 'test' for each window."""
    a, b = load_part(folder, "train"), load_part(folder, "test")
    part = np.array(["train"] * len(a[0]) + ["test"] * len(b[0]))
    return np.concatenate([a[0], b[0]]), np.concatenate([a[1], b[1]]), np.concatenate([a[2], b[2]]), part
