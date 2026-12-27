#!/usr/bin/env node
import { execFileSync } from "node:child_process";
import { copyFileSync, existsSync, rmSync, statSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const scriptsDir = path.dirname(fileURLToPath(import.meta.url));
const pkgDir = path.resolve(scriptsDir, "..");
const repoDir = path.resolve(pkgDir, "..", "..");
const distDir = path.join(pkgDir, "dist");

rmSync(distDir, { recursive: true, force: true });

for (const name of ["LICENSE", "NOTICE"]) {
  const src = path.join(repoDir, name);
  if (existsSync(src)) {
    copyFileSync(src, path.join(pkgDir, name));
  }
}

const tscCandidates = [
  path.join(pkgDir, "node_modules", ".bin", "tsc"),
  path.join(repoDir, "packages", "core", "node_modules", ".bin", "tsc"),
];
const tscBin = tscCandidates.find((p) => existsSync(p)) ?? "tsc";

console.log("Compiling @bluefox/docs TypeScript...");
execFileSync(tscBin, ["-p", path.join(pkgDir, "tsconfig.json")], {
  cwd: pkgDir,
  stdio: "inherit",
});

const dictOut = path.join(distDir, "dictionaries.postcard");
const prebuiltDict = process.env.BLUEFOX_DICTIONARIES_FILE;
if (prebuiltDict && existsSync(prebuiltDict)) {
  copyFileSync(prebuiltDict, dictOut);
} else {
  console.log("Building lazy ICU4X word-break dictionaries (dictionaries.postcard)...");
  execFileSync(
    "cargo",
    [
      "run",
      "--release",
      "-q",
      "-p",
      "bluefox-docs",
      "--features",
      "datagen",
      "--bin",
      "bluefox-docs-data",
      "--",
      dictOut,
    ],
    { cwd: repoDir, stdio: "inherit" },
  );
}
const bytes = statSync(dictOut).size;
console.log(`dictionaries.postcard: ${(bytes / 1048576).toFixed(2)} MiB`);
console.log("Build complete.");
