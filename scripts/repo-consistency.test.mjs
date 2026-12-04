import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");

function readJson(path) {
  return JSON.parse(readFileSync(join(root, path), "utf8"));
}

test("MANIFEST.json matches git-tracked files", () => {
  const manifest = readJson("MANIFEST.json");
  const tracked = execFileSync("git", ["ls-files"], { cwd: root, encoding: "utf8" })
    .split("\n")
    .map((line) => line.trim())
    .filter((line) => line !== "" && line !== "MANIFEST.json");
  assert.deepEqual(manifest.files, tracked);
  assert.equal(manifest.file_count, tracked.length);
});

test("N-API generated loader files are pinned to LF line endings", () => {
  for (const path of ["packages/utilitycss-napi/index.js", "packages/utilitycss-napi/index.d.ts"]) {
    const attrs = execFileSync("git", ["check-attr", "eol", "--", path], { cwd: root, encoding: "utf8" });
    assert.match(attrs, /eol: lf/, `${path} must keep LF endings so native builds do not dirty Windows checkouts`);
  }
});

test("adapter packages declare runtime engines matching the README", () => {
  const readme = readFileSync(join(root, "README.md"), "utf8");
  for (const name of ["node", "vite", "wasm", "napi"]) {
    const pkg = readJson(`packages/utilitycss-${name}/package.json`);
    assert.equal(pkg.engines?.node, ">=20.0.0", `@utilitycss/${name} declares Node 20+`);
  }
  const bun = readJson("packages/utilitycss-bun/package.json");
  assert.equal(bun.engines?.bun, ">=1.4.0", "@utilitycss/bun declares Bun 1.4+");
  assert.match(readme, /Node\.js\*\* 20\+/, "README declares the Node floor");
  assert.match(readme, /Bun\*\* 1\.4\+/, "README declares the Bun floor");
});

test("release check does not fail Bun example smoke when workspace install evidence is unavailable", () => {
  const source = readFileSync(join(root, "scripts", "release-check.mjs"), "utf8");
  assert.match(
    source,
    /if \(npmReady\) \{[\s\S]*Bun fullstack example verify[\s\S]*\} else \{[\s\S]*skip\("Bun fullstack example verify", "clean npm install failed"\)/,
    "Bun example smoke checks must be skipped instead of failed when their workspace dependencies were never installed"
  );
});
test("release check runs malformed-input property tests", () => {
  const source = readFileSync(join(root, "scripts", "release-check.mjs"), "utf8");
  assert.match(
    source,
    /run\("Malformed input property tests", "cargo", \["test", "malformed", "--workspace", "--all-features"\]\)/,
    "release evidence must include malformed-input property tests"
  );
});

test("release check builds the native artifact before the Vite smoke", () => {
  const source = readFileSync(join(root, "scripts", "release-check.mjs"), "utf8");
  const nativeBuild = source.indexOf('runJsTask("Current-platform native build", "build:native")');
  const viteSmoke = source.indexOf('runReleaseNpm("Vite production smoke", ["run", "smoke:vite"])');
  assert.notEqual(nativeBuild, -1, "release check includes the native build");
  assert.notEqual(viteSmoke, -1, "release check includes the Vite smoke");
  assert.ok(nativeBuild < viteSmoke, "Vite smoke must run after the native artifact is built");
});
