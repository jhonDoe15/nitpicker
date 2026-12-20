import { serveRequests } from './hosted-requests.mts';

await serveRequests(process.stdin, {
  process,
  statusDescriptor: 3,
  stderrDescriptor: 2,
  reportResident: true,
});
process.exit(0);
