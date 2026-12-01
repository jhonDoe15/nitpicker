import fs from 'node:fs'; import { Transform, PassThrough, Readable, pipeline } from 'node:stream'; export function run(a, res) { fs.createReadStream(a).pipe(createGzip()).pipe(res); }
