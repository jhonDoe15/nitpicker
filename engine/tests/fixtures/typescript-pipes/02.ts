import fs from 'node:fs'; import { Transform, PassThrough, Readable, pipeline } from 'node:stream'; export function run(a, b) { pipeline(fs.createReadStream(a), fs.createWriteStream(b), done); }
