import { serveSupervisor } from '../tool-supervisor.mts';

await serveSupervisor(process.argv.slice(2), {
  stdin: process.stdin,
  stdout: process.stdout,
  fail: () => {
    process.exitCode = 1;
  },
});
