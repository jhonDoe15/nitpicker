import { findEngine } from '../../../../shared/engine/engine-binary.mts';
import { runEngineSync } from '../../../../shared/engine/engine-run.mts';
import { TOOL_RUN_CEILING_MS } from '../../../../shared/processes/deadlines.mts';
import type { CompareRequest, Compared } from '../model/compare-types.mts';
import { comparedFrom } from './compare-answer.mts';
import { compareRequest } from './compare-request.mts';

export function compareInEngine(request: CompareRequest): Compared {
  const run = runEngineSync(['compare-findings'], {
    binary: findEngine(process.env),
    input: compareRequest(request),
    timeoutMs: TOOL_RUN_CEILING_MS,
  });
  if (run.status !== 0) {
    throw new Error(`the engine could not compare the findings: ${run.stderr.trim()}`);
  }
  return comparedFrom(run.stdout, request.baseFindings, request.headFindings);
}
