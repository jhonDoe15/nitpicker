import * as fs from 'fs'; export const run = (bucket, sink) => bucket.file('x').createReadStream().pipe(sink).on('finish', done);
