// Checks that this computer has what MakeShyft needs to build.
import { execFileSync } from "node:child_process";
import { existsSync, readFileSync, statfsSync } from "node:fs";
import { join } from "node:path";

const RUST_MIN_MINOR = 92; // Rust 1.92, needed by Tauri 2.13
const ANDROID_API = 37;
const NDK_MAJOR = 29;
const JAVA_MIN = 17;
const LOW_DISK_GB = 10;
const ANDROID_TARGETS = [
  "aarch64-linux-android",
  "armv7-linux-androideabi",
  "i686-linux-android",
  "x86_64-linux-android",
];

let problems = 0;

function check(name, run) {
  try {
    console.log(`  OK    ${name}: ${run()}`);
  } catch (error) {
    problems++;
    console.log(`  FAIL  ${name}: ${error.message}`);
  }
}

function output(command, args, fix) {
  try {
    return execFileSync(command, args, { encoding: "utf8", stdio: "pipe" });
  } catch {
    throw new Error(fix);
  }
}

function folderFrom(variable) {
  const folder = process.env[variable];
  if (!folder) throw new Error(`${variable} is not set`);
  if (!existsSync(folder)) {
    throw new Error(`${variable} points to a missing folder: ${folder}`);
  }
  return folder;
}

console.log("\nMakeShyft setup check\n");

check("Rust", () => {
  const text = output("rustc", ["--version"], "not working; reinstall it with rustup");
  const [, major, minor] = text.match(/(\d+)\.(\d+)/).map(Number);
  if (major === 1 && minor < RUST_MIN_MINOR) {
    throw new Error(`found 1.${minor}, need 1.${RUST_MIN_MINOR} or newer; run: rustup update`);
  }
  return text.trim();
});

check("Rust Android targets", () => {
  const text = output("rustup", ["target", "list", "--installed"], "rustup is not working");
  const installed = text.split(/\s+/);
  const missing = ANDROID_TARGETS.filter((target) => !installed.includes(target));
  if (missing.length) {
    throw new Error(`missing; run: rustup target add ${missing.join(" ")}`);
  }
  return "all 4 installed";
});

check("Java", () => {
  const release = readFileSync(join(folderFrom("JAVA_HOME"), "release"), "utf8");
  const version = release.match(/JAVA_VERSION="([^"]+)"/)[1];
  if (parseInt(version) < JAVA_MIN) {
    throw new Error(`found ${version}, need ${JAVA_MIN} or newer`);
  }
  return version;
});

check(`Android API ${ANDROID_API}`, () => {
  const platforms = join(folderFrom("ANDROID_HOME"), "platforms");
  const found = [`android-${ANDROID_API}.0`, `android-${ANDROID_API}`].find((name) =>
    existsSync(join(platforms, name, "android.jar")),
  );
  if (!found) throw new Error("not installed; add it in Android Studio's SDK Manager");
  return found;
});

check("Android NDK", () => {
  const file = join(folderFrom("NDK_HOME"), "source.properties");
  const version = readFileSync(file, "utf8").match(/Pkg\.Revision\s*=\s*(\S+)/)[1];
  if (parseInt(version) !== NDK_MAJOR) {
    throw new Error(`NDK_HOME points to ${version}, need version ${NDK_MAJOR}`);
  }
  return version;
});

// Low space is a warning, since a small rebuild may still fit.
const disk = statfsSync(process.cwd());
const freeGb = (disk.bavail * disk.bsize) / 1024 ** 3;
const low = freeGb < LOW_DISK_GB;
console.log(
  `  ${low ? "WARN" : "OK  "}  Disk space: ${freeGb.toFixed(1)} GB free` +
    (low ? "; run cargo clean to free some" : ""),
);

console.log(problems ? `\n${problems} problem(s) to fix.\n` : "\nReady to build.\n");
process.exitCode = problems ? 1 : 0;
