import { copyFileSync, existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { spawnSync } from "node:child_process";
import path from "node:path";

const root = process.cwd();
const srcDll = path.join(root, "src-tauri", "target", "release", "DirectML.dll");
const resDir = path.join(root, "src-tauri", "resources");
const dstDll = path.join(resDir, "DirectML.dll");
const tauriScript = path.join(root, "node_modules", "@tauri-apps", "cli", "tauri.js");

function run(args) {
  const res = spawnSync(process.execPath, [tauriScript, ...args], { stdio: "inherit" });
  if (res.status !== 0) {
    process.exit(res.status ?? 1);
  }
}

// 1. Build release binary without resource validation (ensures ort-sys produces DirectML.dll first)
run(["build", "--no-bundle"]);

if (!existsSync(srcDll)) {
  console.error(`Expected DirectML.dll at ${srcDll}, but it was not found.`);
  process.exit(1);
}

// 2. Stage a real (dereferenced) copy of DirectML.dll in src-tauri/resources/ to avoid symlink self-copy issues
mkdirSync(resDir, { recursive: true });
try {
  copyFileSync(srcDll, dstDll);
} catch {
  writeFileSync(dstDll, readFileSync(srcDll));
}

// 3. Bundle the already-built release binary + staged DirectML.dll into the NSIS installer
run(["bundle", "--config", "src-tauri/tauri.release.conf.json"]);
