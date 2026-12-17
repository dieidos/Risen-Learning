# Iris: source, licence, fingerprint

`iris.csv` is Fisher's Iris data, as the UCI Machine Learning Repository corrects it (`bezdekIris.data`), byte for
byte. It ships in this repository and is never downloaded when an example runs.

- **Author**: R. A. Fisher, "The use of multiple measurements in taxonomic problems", *Annals of Eugenics* 7 (1936).
- **Repository**: UCI Machine Learning Repository, *Iris*, https://archive.ics.uci.edu/dataset/53/iris,
  doi:10.24432/C56C76.
- **Licence**: Creative Commons Attribution 4.0 International (CC BY 4.0),
  https://creativecommons.org/licenses/by/4.0/. Credit Fisher (1936) and the UCI repository wherever the data is
  shown again.
- **Changes**: none. The file name is the only change: `bezdekIris.data` became `iris.csv`.
- **Format**: 150 rows, no header: sepal length, sepal width, petal length, petal width (cm), then the species;
  50 rows per species. The file ends with an empty line, which the reader skips.
- **Why `bezdekIris.data`**: UCI's older `iris.data` has two known errors against Fisher's paper, in rows 35 and 38.
  `bezdekIris.data` corrects them (row 35: `4.9,3.1,1.5,0.2`; row 38: `4.9,3.6,1.4,0.1`).

## Verify the file

- **File** · `iris.csv` (4,551 bytes)
- **Source** · [UCI’s corrected Iris data](https://archive.ics.uci.edu/ml/machine-learning-databases/iris/bezdekIris.data)
- **SHA-256** · `0fed2a99db77ec533a62dc66894d3ec6df3b58b6a8f3cf4a6b47e4086b7f97dc`

Keep the published bytes and LF line endings unchanged. The examples check the SHA-256 digest before
parsing any rows. If it differs, they stop with `IRIS_ALTERED`.
