import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { dirname, join } from "node:path";

const here = dirname(fileURLToPath(import.meta.url));
const data = readFileSync(join(here, "data.txt"), "utf8").trim();
if (data !== "node-api-fs: ok") throw new Error(`unexpected data: ${data}`);
console.log(data);
