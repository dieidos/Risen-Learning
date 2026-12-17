// Include the four journeys and their shared steps, never the CI door or its fixtures.
"use strict";
const fs = require("node:fs");
const path = require("node:path");
const dist = path.join(__dirname, "dist");
const source = path.join(__dirname, "..", "python", "examples", "data");
for (const dir of ["test", "hello"]) {
  const data = path.join(dist, dir, "data");
  fs.mkdirSync(data, {recursive: true});
  for (const file of ["iris.csv", "IRIS-SOURCE.md"]) {
    fs.copyFileSync(path.join(source, file), path.join(data, file));
  }
}
const journeys = { shop: "hello_dev_shop", accounts: "hello_dev_accounts", iris: "hello_dts_iris", har: "hello_dts_har" };
for (const name of ["hello_dev_world", "dev_steps", "door_steps", "snippets"]) journeys[name] = name;
for (const [target, moduleName] of Object.entries(journeys)) {
  fs.copyFileSync(path.join(dist, "test", moduleName + ".js"), path.join(dist, "hello", target + ".js"));
}
