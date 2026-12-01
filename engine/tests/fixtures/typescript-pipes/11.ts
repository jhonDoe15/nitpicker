import { pipeline } from 'node:stream/promises'; import fs from 'node:fs'; export async function run(a, b) { await pipeline(fs.createReadStream(a), fs.createWriteStream(b)); }
