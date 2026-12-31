import { libcOfProcess } from '../../../../../../core/tooling/native-binary/libc/libc.mts';
import { checkoutModuleUrl } from '../../../../../../shared/paths/checkout-module.mts';
import { resolveMaxParallel } from '../../../../../../shared/processes/machine-capacity.mts';
import { workerBridge } from '../../../../../../shared/processes/workers/worker-bridge.mts';
import { valueOr } from '../../../../../../shared/values/attempt/attempt.mts';
import { isPlainObject } from '../../../../../../shared/values/readers.mts';
import type { Environment } from '../../../../../../shared/processes/environment.mts';
import type { ProcessContext, SideLane, SpawnResult } from '../../typed/process-types.mts';

const ANSWER_GRACE_MS = 60_000;
const WORKER = checkoutModuleUrl(new URL('side-lane-worker.mjs', import.meta.url));

const TIMEOUT_STATUS = 124;
const TIMED_OUT: SpawnResult = {
  status: TIMEOUT_STATUS,
  stdout: '',
  stderr: '',
  error: { code: 'ETIMEDOUT', message: 'the side lane gave no answer in time' },
};

function isSpawnResult(value: unknown): value is SpawnResult {
  return isPlainObject(value) && 'status' in value;
}

export function openSideLane(script: URL = WORKER): SideLane {
  libcOfProcess();
  const bridge = workerBridge(script);
  let queuedMs = ANSWER_GRACE_MS;
  return {
    begin(call) {
      queuedMs += call.options.timeout;
      const settle = bridge.begin(call, queuedMs);
      return () => {
        const answer = settle();
        if (answer.kind === 'timeout') {
          return TIMED_OUT;
        }
        return answer.kind === 'answer' && isSpawnResult(answer.reply) ? answer.reply : undefined;
      };
    },
    stop: bridge.stop,
  };
}

export function sideLaneFor(
  { spawn }: Pick<ProcessContext, 'spawn'>,
  environment: Environment,
): SideLane | undefined {
  const processes = valueOr(() => resolveMaxParallel(environment), 1);
  return spawn === undefined && processes > 1 ? openSideLane() : undefined;
}
