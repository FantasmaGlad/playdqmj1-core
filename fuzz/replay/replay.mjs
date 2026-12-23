import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";

const [path, folder] = process.argv.slice(2);
const module = new WebAssembly.Module(readFileSync(path));
const names = readdirSync(folder).sort();
if (names.length === 0) {
  throw new Error(`${folder} holds no input`);
}

Error.stackTraceLimit = 64;
let failures = 0;
let target = new WebAssembly.Instance(module).exports;
for (const name of names) {
  const input = readFileSync(join(folder, name));
  try {
    const start = target.reserve(input.length);
    new Uint8Array(target.memory.buffer, start, input.length).set(input);
    target.replay(start, input.length);
  } catch (error) {
    failures += 1;
    console.error(`${join(folder, name)}: ${error.stack}`);
    target = new WebAssembly.Instance(module).exports;
  }
}
console.log(`${folder}: ${names.length} inputs, ${failures} failures`);
process.exitCode = failures === 0 ? 0 : 1;
