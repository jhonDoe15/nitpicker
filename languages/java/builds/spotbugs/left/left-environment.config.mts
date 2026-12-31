import type { EngineEnvironment } from '../../../../../shared/engine/engine-run.mts';

export function runEnvironment(variables: EngineEnvironment = process.env): EngineEnvironment {
  return variables;
}
