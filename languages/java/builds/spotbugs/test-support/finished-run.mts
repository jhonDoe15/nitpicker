import { writtenEmptySpotbugsReport } from '../detectors/spotbugs-plan.mts';
import {
  startSpotbugsOnEngine,
  type SpotbugsEnginePlan,
  type SpotbugsEngineStart,
} from '../spotbugs-engine.mts';

function argumentsAfter(start: SpotbugsEngineStart, reportDir: string): readonly string[] {
  if (!start.finish()) {
    return start.handBack;
  }
  if (!start.alone) {
    return start.arguments;
  }
  writtenEmptySpotbugsReport(reportDir);
  return [];
}

export function finishedSpotbugsRun(
  plan: SpotbugsEnginePlan,
  environment: Parameters<typeof startSpotbugsOnEngine>[1],
  hooks: Parameters<typeof startSpotbugsOnEngine>[2] = {},
): readonly string[] {
  const start = startSpotbugsOnEngine(plan, environment, hooks);
  return start === undefined ? [] : argumentsAfter(start, plan.reportDir);
}
