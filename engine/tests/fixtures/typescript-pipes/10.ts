export const run = (source, sink) => source.pipe(sink).on('finish', done);
