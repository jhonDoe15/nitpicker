import { createReadStream } from 'fs'; export const run = (a, b) => createReadStream(a).pipe(b).on('end', done);
