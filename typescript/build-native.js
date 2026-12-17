// Source builds only. Installing the npm archive never invokes a compiler.
"use strict";
const fs = require("node:fs");
const path = require("node:path");
const { execFileSync } = require("node:child_process");
const os = require("node:os");
const paths = [os.homedir(), process.env.CARGO_HOME || path.join(os.homedir(), ".cargo"),
  path.resolve(__dirname, "..")];
const target = process.platform + "-" + process.arch;
const dir = path.join(__dirname, "native");
const file = path.join(dir, target + ".node");
if (!process.argv.includes("--check")) {
  const cwd = path.join(__dirname, "../core/node");
  const opts = { cwd, encoding: "utf8" };
  const meta = JSON.parse(execFileSync("cargo", ["metadata", "--locked", "--format-version=1", "--no-deps"], opts));
  paths.push(meta.target_directory);
  const flags = process.env.CARGO_ENCODED_RUSTFLAGS
    ? process.env.CARGO_ENCODED_RUSTFLAGS.split("\x1f")
    : (process.env.RUSTFLAGS || "").split(/\s+/).filter(Boolean);
  for (const [i, prefix] of paths.entries()) flags.push("--remap-path-prefix=" + prefix + "=/src/" + i);
  const env = { ...process.env, CARGO_ENCODED_RUSTFLAGS: flags.join("\x1f") };
  execFileSync("cargo", ["build", "--locked", "--release"], { cwd, env, stdio: "inherit" });
  const lib = { win32: "risen_learning_node.dll", darwin: "librisen_learning_node.dylib", linux: "librisen_learning_node.so" }[process.platform];
  fs.mkdirSync(dir, { recursive: true });
  fs.copyFileSync(path.join(meta.target_directory, "release", lib), file);
  if (process.platform === "darwin") {
    // ld can default LC_ID_DYLIB to the absolute output path. Relocate the
    // copied library and refresh its ad-hoc signature before loading it.
    const id = execFileSync("otool", ["-D", file], opts).trim().split("\n").at(-1);
    if (path.isAbsolute(id)) {
      execFileSync("install_name_tool", ["-id", "@rpath/" + path.basename(file), file], opts);
      execFileSync("codesign", ["--force", "--sign", "-", file], opts);
    }
  }
}
for (const name of fs.readdirSync(dir)) {
  if (!/^(win32|darwin|linux)-(x64|arm64)\.node$/.test(name)) throw new Error("Unexpected native file: " + name);
  const bytes = fs.readFileSync(path.join(dir, name));
  const text = bytes.toString("latin1").replaceAll("\\", "/").toLowerCase();
  const local = paths.findIndex(p => p.length > 2 && text.includes(p.replaceAll("\\", "/").toLowerCase()));
  if (local >= 0) {
    throw new Error(name + " contains a local build path (" + ["home", "cargo", "workspace", "target"][local] + ")");
  }
  if (bytes.includes(Buffer.from([0, 97, 115, 109, 1, 0, 0, 0]))) throw new Error(name + " embeds WebAssembly");
}
const binding = require(file);
for (const name of ["Ledger", "parse_json", "fingerprint", "prepare", "reply", "sealAtRest"]) {
  if (typeof binding[name] !== "function") throw new Error("Incomplete Node binding: " + name);
}
