import { replayFailureText, serve, workerOf } from './worker/serve.mts';

await serve({
  ...workerOf(process.argv.slice(2), process.cwd(), process.env),
  replayFailed: (error) => {
    process.stderr.write(replayFailureText(error));
  },
});
