# HAR: source, licence, fingerprints

`examples/har_world.py` plays on the UCI HAR dataset, *Human Activity Recognition Using Smartphones*. Unlike Iris,
it does not ship here (61 MB): you download it yourself, and the example only reads the folder you give it. It
never downloads anything.

The example reads the windows with numpy (`pip install numpy`). The SDK itself never needs numpy:
`import risen_learning` works without it.

- **Authors**: D. Anguita, A. Ghio, L. Oneto, X. Parra, J. L. Reyes-Ortiz, "A Public Domain Dataset for Human
  Activity Recognition Using Smartphones", *ESANN 2013*.
- **Repository**: UCI Machine Learning Repository, *Human Activity Recognition Using Smartphones*,
  https://archive.ics.uci.edu/dataset/240/human+activity+recognition+using+smartphones, doi:10.24432/C54S4K.
- **Licence**: Creative Commons Attribution 4.0 International (CC BY 4.0),
  https://creativecommons.org/licenses/by/4.0/. Credit the authors and the UCI repository wherever the data is shown again.
- **What you get**: the UCI archive (`human+activity+recognition+using+smartphones.zip`) holds
  `UCI HAR Dataset.zip` (60 999 314 bytes, sha256 `2045e435c955214b38145fb5fa00776c72814f01b203fec405152dac7d5bfeb0`).
  Unzip it: the folder `UCI HAR Dataset` is the one to give the example.
- **What is read**: 30 volunteers, a phone at the waist, 2.56 s windows (128 samples at 50 Hz), six activities.
  Only the raw inertial signals and each window's activity and person: the 561 features UCI computed are not read.
  21 persons are in `train`, 9 in `test`.

The example checks each file's size and sha256 before it reads a single number. A file with any other fingerprint is
refused by name (`HAR_ALTERED`), a missing one too (`HAR_MISSING`).

| File (in `UCI HAR Dataset/`) | Bytes | sha256 |
|---|---|---|
| `train/Inertial Signals/total_acc_x_train.txt` | 15071600 | `41a7fe1da7b529cc6c2c3d7df97c98752bea74d7a142673dd59c7820fad3b5e6` |
| `train/Inertial Signals/total_acc_y_train.txt` | 15071600 | `03bd3a80c0c04bf354597ad62920158b4b6605e157d856a1aab9abb357d40c5d` |
| `train/Inertial Signals/total_acc_z_train.txt` | 15071600 | `5be3b593f88d49bb8f740c1c41379fc928ea8608d706594ebbba81cd800a5a33` |
| `train/Inertial Signals/body_acc_x_train.txt` | 15071600 | `89f7bf5e360384804439d00f463dd2f717c452c683cac6c0a09b1a191d8ce4a2` |
| `train/Inertial Signals/body_acc_y_train.txt` | 15071600 | `4775a586a5a1acc6706edee08c685835daea7bc1d9274e7e7e8d660fea173944` |
| `train/Inertial Signals/body_acc_z_train.txt` | 15071600 | `9155718981ff1331dcd2d30aee545905ffba71af9ece5a08d6dfdeeb7d2ec4fb` |
| `train/Inertial Signals/body_gyro_x_train.txt` | 15071600 | `423f6806f09059de3c1f443cf1d04a3c3907dc7ee17b5d296ed775b07aa6cde6` |
| `train/Inertial Signals/body_gyro_y_train.txt` | 15071600 | `42419d8aaefd1a319561998defb167bfa57f7e51d656b6012d5a59c0b10f5260` |
| `train/Inertial Signals/body_gyro_z_train.txt` | 15071600 | `05bc629faee918b0f5b99cd2e68f860c785889627ec8efeb85c29282f3963988` |
| `train/y_train.txt` | 14704 | `415b3357e2e2d5e70a45c781947c6bdd80e0410a579d862eedcd6bbce3c694ef` |
| `train/subject_train.txt` | 20152 | `66e1e2fbe9b396fa5155f531dc3348c803f503be663e2318772d49947db9153a` |
| `test/Inertial Signals/total_acc_x_test.txt` | 6041350 | `ea71c339c828561bc1dc6f7301a54aeb7e61e6312cb2387ebaea832ffd04203d` |
| `test/Inertial Signals/total_acc_y_test.txt` | 6041350 | `32692c617b40c16e020bf059a316bd6bf3a63d771f030dfc5fa4003f390b6f67` |
| `test/Inertial Signals/total_acc_z_test.txt` | 6041350 | `622ddf1d9532fbe340472074ef1edd1a2f58aa332682542bb36a8c03c9ba9e04` |
| `test/Inertial Signals/body_acc_x_test.txt` | 6041350 | `c07eb8ee8c76eafcd94b42111082700e10f4956b769fbbb0d5413c14f38774fa` |
| `test/Inertial Signals/body_acc_y_test.txt` | 6041350 | `0ed0057b41f6870b16a6953ef17f6d42bc5542fa304319fb6b7f424dd3380f0b` |
| `test/Inertial Signals/body_acc_z_test.txt` | 6041350 | `a2b58317137533bdbf2342bf301ae854c15b1168259cc7b582c2dd131e3d81d5` |
| `test/Inertial Signals/body_gyro_x_test.txt` | 6041350 | `fb4f27f13e4e08055043f34ed52f6d8bbe8ebce7dff9475ff92be03b3d3f607c` |
| `test/Inertial Signals/body_gyro_y_test.txt` | 6041350 | `d2501166b2b1f645b51f722fcf31f3aa1e9a3edae18d49322612f37b4495cb80` |
| `test/Inertial Signals/body_gyro_z_test.txt` | 6041350 | `90a18ce534be0dfc616cefdac9874e2ea599ae20421cd161361c2a33f40cfa5e` |
| `test/y_test.txt` | 5894 | `2a94cb53ca46b956c1b2aebd4a09a72badd8a8e9ea9cdfe9f31b3306a08666bb` |
| `test/subject_test.txt` | 7934 | `63b8c577f4a85431c06bd87f6384608c90a9f72f05c7956dd21255dc63515c07` |
