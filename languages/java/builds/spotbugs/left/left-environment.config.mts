import type { EngineEnvironment } from '../../../../../shared/engine/engine-run.mts';

export function runEnvironment(): EngineEnvironment {
  return process.env;
}
