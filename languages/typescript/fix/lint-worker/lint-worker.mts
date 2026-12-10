import { serve, workerOf } from './worker/serve.mts';

await serve(
  workerOf(process.argv.slice(2), process.cwd(), process.env, (text) => {
    process.stderr.write(text);
  }),
);
