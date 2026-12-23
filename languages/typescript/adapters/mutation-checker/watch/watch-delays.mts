import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';
import { isTypeScriptApi } from '../../../../../shared/values/boundaries/typescript-guard.mts';

type Schedule = (
  callback: (...values: unknown[]) => void,
  delayMs: number,
  ...values: unknown[]
) => unknown;

type DelayedSystem = { setTimeout?: Schedule };

export function withoutDelay(schedule: Schedule): Schedule {
  return (callback, _delayMs, ...values) => schedule(callback, 0, ...values);
}

export function checkerTypescript(): DelayedSystem {
  const checker = fileURLToPath(import.meta.resolve('@stryker-mutator/typescript-checker'));
  const api: unknown = createRequire(checker)('typescript');
  if (!isTypeScriptApi(api)) {
    throw new TypeError("The TypeScript API of Stryker's checker does not load");
  }
  return api.sys;
}

export function removeWatchDelays(): void {
  const system = checkerTypescript();
  if (system.setTimeout !== undefined) {
    system.setTimeout = withoutDelay(system.setTimeout);
  }
}
