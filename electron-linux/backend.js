// WhatsNow for Linux: the connection to the Rust backend.
// Authored and maintained solely by @benedictusrey.
"use strict";

const { spawn } = require("node:child_process");
const readline = require("node:readline");

class Backend {
  #child;
  #next = 1;
  #waiting = new Map();
  #apply;

  /** `apply(actions)` carries out what Rust decided and returns any warnings. */
  constructor(binary, args, { apply, onExit }) {
    this.#apply = apply;
    this.#child = spawn(binary, args, { stdio: ["pipe", "pipe", "inherit"] });
    this.#child.stdin.on("error", () => {}); // reported by "exit"
    readline.createInterface({ input: this.#child.stdout }).on("line", (line) => this.#read(line));
    const gone = (reason) => {
      for (const { reject } of this.#waiting.values()) reject("WhatsNow is closing.");
      this.#waiting.clear();
      onExit(reason);
    };
    this.#child.once("error", gone);
    this.#child.once("exit", gone);
  }

  #read(line) {
    const { id, value, error, actions } = JSON.parse(line);
    const request = this.#waiting.get(id);
    this.#waiting.delete(id);
    const warnings = this.#apply(actions);
    if (error !== undefined) request?.reject(error);
    else request?.resolve(warnings.length ? [value, ...warnings].filter(Boolean).join("; ") : value);
  }

  request(method, params) {
    return new Promise((resolve, reject) => {
      const id = this.#next++;
      this.#waiting.set(id, { resolve, reject });
      this.#child.stdin.write(`${JSON.stringify({ id, method, params })}\n`);
    });
  }

  stop() {
    this.#child.stdin.end();
  }
}

module.exports = { Backend };
