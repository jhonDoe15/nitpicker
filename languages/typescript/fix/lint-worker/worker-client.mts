import { commandLinePass, lintThroughWorker } from './worker/client.mts';

const { status, stdout, stderr } = await lintThroughWorker(
  commandLinePass(process.argv.slice(2), process.cwd(), process.ppid),
);
process.stdout.write(stdout);
process.stderr.write(stderr);
process.exitCode = status;
