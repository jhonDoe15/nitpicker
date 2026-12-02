import fs from 'node:fs'; import { Transform, PassThrough, Readable, pipeline } from 'node:stream'; export function run(a, b) { const out = fs.createWriteStream(b); return out; }
