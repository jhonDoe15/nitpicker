import { findEngine } from '../../../../../shared/engine/engine-binary.mts';
import { engineEnvironment } from '../../../../../shared/engine/engine-environment.config.mts';

/**
 * The rows a job without an engine binary adds to an expected list, and none where the engine runs.
 * The effects rules run only on the engine and the e2e jobs carry none: every module then gets one
 * `effects/effects-unavailable` notice, which the preset e2e tests list among their findings. The
 * engine also runs `ThreadLocalNeverRemoved` and says which `IoCallInLoop` rows of PMD stay, so a
 * test of those rows names the two rules here to leave them out where no engine can decide them.
 */
export function withoutEngine<Row>(...rows: Row[]): Row[] {
  return findEngine(engineEnvironment()) === undefined ? rows : [];
}
