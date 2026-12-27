// Finds the program `coli` and asks it things. It is always started directly, without a shell, so
// that spaces, quotes and accents in the names of files are never a problem.
"use strict";

const { execFile } = require("child_process");
const fs = require("fs");
const os = require("os");
const path = require("path");

/** Where the installers put Colibri: VS Code only sees a new PATH after a restart. */
const INSTALLED = [".colibri/bin", ".colibri/app", ".colibri"].map((d) => path.join(os.homedir(), d));
const PROGRAM = process.platform === "win32" ? "coli.exe" : "coli";

function isFile(file) {
  try {
    return fs.statSync(file).isFile();
  } catch {
    return false;
  }
}

/** The full path of `coli`, or null. `chosen` is the setting `colibri.path`: the program or its folder. */
function find(chosen, env = process.env) {
  if (chosen) {
    const file = chosen.replace(/^~(?=[/\\]|$)/, os.homedir());
    return [file, path.join(file, PROGRAM)].find((f) => path.isAbsolute(f) && isFile(f)) || null;
  }
  // a name alone, or a folder like ".", could start a program of the folder that is open
  const folders = (env.PATH || env.Path || "").split(path.delimiter).filter((d) => path.isAbsolute(d));
  return [...folders, ...INSTALLED].map((d) => path.join(d, PROGRAM)).find(isFile) || null;
}

/**
 * What coli says is in the language of VS Code. When VS Code is in English, coli chooses: many
 * people have VS Code in English on a computer in another language.
 */
let spoken = {};
function speak(name) {
  spoken = process.env.COLIBRI_LANG || /^en\b/.test(name) ? {} : { COLIBRI_LANG: name };
}
const language = () => spoken;

/** Starts coli and gives { code, out }. `stop()` ends it before. */
function start(coli, args, cwd, input) {
  let child;
  const done = new Promise((resolve) => {
    const options = { cwd, env: { ...process.env, ...spoken }, timeout: 10000, killSignal: "SIGKILL", maxBuffer: 1 << 24, windowsHide: true };
    child = execFile(coli, args, options, (error, out) => resolve({ code: error ? error.code : 0, out }));
    child.stdin.on("error", () => {}); // it stopped before reading everything
    child.stdin.end(input);
  });
  return { done, stop: () => child.kill("SIGKILL") };
}

/**
 * Checks the program `file`, with `text` instead of what is on the disk for the file `changed`.
 * `done` gives { mistakes: [{ file, line, column, message, hint, text }], unchecked: ["name"] },
 * With a coli that doesn't know `--json` yet, it also gives `old: true`.
 */
function check(coli, file, changed, text) {
  const cwd = path.dirname(file);
  const { done, stop } = start(coli, ["check", "--json", file, "--text", changed], cwd, text);
  const read = ({ code, out }) => {
    try {
      const answer = JSON.parse(out);
      for (const m of answer.mistakes) {
        // a module that comes with Colibri has only a name
        m.file = m.file.endsWith(".coli") ? path.resolve(cwd, m.file.replace(/^\\\\\?\\/, "")) : null;
      }
      return answer;
    } catch {
      return { mistakes: [], unchecked: [], old: code === 1 }; // else it was stopped, or too slow
    }
  };
  return { done: done.then(read), stop };
}

/** The text after `coli tidy`, or null when it can't be done (a mistake, or a coli without `tidy`). */
async function tidy(coli, text) {
  const folder = fs.mkdtempSync(path.join(os.tmpdir(), "colibri-"));
  try {
    const file = path.join(folder, "program.coli");
    fs.writeFileSync(file, text);
    const { code } = await start(coli, ["tidy", file], folder, "").done;
    return code === 0 ? fs.readFileSync(file, "utf8") : null;
  } finally {
    fs.rmSync(folder, { recursive: true, force: true });
  }
}

module.exports = { find, check, tidy, isFile, speak, language };
