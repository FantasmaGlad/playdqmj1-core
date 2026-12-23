import { readFileSync } from "node:fs";
import { basename } from "node:path";

Error.stackTraceLimit = 64;
const [path] = process.argv.slice(2);
const module = new WebAssembly.Module(readFileSync(path));
const { main } = new WebAssembly.Instance(module).exports;
const status = main(0, 0);
console.log(`${basename(path)}: ${status === 0 ? "OK" : `status ${status}`}`);
process.exitCode = status === 0 ? 0 : 1;
