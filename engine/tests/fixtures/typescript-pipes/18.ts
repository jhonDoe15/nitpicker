import fs from 'node:fs'; import { Transform, PassThrough, Readable, pipeline } from 'node:stream'; export function run(a, b) { return fs.createReadStream(a).pipe(fs.createWriteStream(b)); }
