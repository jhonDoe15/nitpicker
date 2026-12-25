import type { EventEmitter } from 'node:events';
import { callUntyped, findingsOf } from '../../adapters/typed/java-values.mts';
import { reviewRuleFindings } from '../project-wide.mts';
import { fieldOf } from '../../../../shared/values/readers.mts';
import { runnerEnvironment } from '../../maven/parallel/calls/call-environment.config.mts';
import { AFTER_BUILD_PARTS } from './after-build/after-build-parts.mts';
import { computeReusePart, reviewPart } from './reuse-ahead.mts';
import { partOf, reviewInputsOf, REUSE_PART } from './reuse-request.mts';

const PLAIN_WARNING = 'Warning';

function afterBuildValue(request: string): unknown {
  const compute = Object.entries(AFTER_BUILD_PARTS).find(([part]) => part === partOf(request));
  return callUntyped(compute?.[1], fieldOf(JSON.parse(request), 'inputs'), {
    environment: runnerEnvironment(),
  });
}

export function computeAheadPart(request: string): unknown {
  const review = reviewInputsOf(request);
  if (review === undefined) {
    return partOf(request) === REUSE_PART
      ? computeReusePart(request)
      : { value: afterBuildValue(request) };
  }
  const { projectRoot, ...inputs } = review;
  return reviewPart(findingsOf(callUntyped(reviewRuleFindings, projectRoot, inputs)));
}

export function plainWarningsOf(source: EventEmitter): readonly string[] {
  const warnings: string[] = [];
  source.on('warning', ({ name, message }: Error) => {
    if (name === PLAIN_WARNING) {
      warnings.push(message);
    }
  });
  return warnings;
}
