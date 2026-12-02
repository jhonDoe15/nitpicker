import fs from 'node:fs'; import { Transform, PassThrough, Readable, pipeline } from 'node:stream'; export function run(a, res) { return fs.createReadStream(a).on('error', fail).pipe(res); }
