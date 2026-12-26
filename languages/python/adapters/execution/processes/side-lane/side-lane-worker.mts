import { serveBridge } from '../../../../../../shared/processes/workers/worker-service.mts';
import type { SpawnCall } from '../../typed/process-types.mts';
import { sendableResult } from './lane-result.mts';

serveBridge({
  answer: (call: SpawnCall) => Promise.resolve(sendableResult(call)),
  errors: process.stderr,
});
