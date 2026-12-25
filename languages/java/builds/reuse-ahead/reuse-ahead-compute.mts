import type { EventEmitter } from 'node:events';
import { reviewRuleFindings } from '../typed/source-rules.mts';
import { runnerEnvironment } from '../../maven/parallel/calls/call-environment.config.mts';
import { AFTER_BUILD_PARTS, type AfterBuildPart } from './after-build/after-build-parts.mts';
import { computeReusePart, reviewPart } from './reuse-ahead.mts';
import { partOf, reviewInputsOf, REUSE_PART } from './reuse-request.mts';

const PLAIN_WARNING = 'Warning';

function isAfterBuildPart(part: string): part is AfterBuildPart {
  return Object.hasOwn(AFTER_BUILD_PARTS, part);
}

function partValue(part: AfterBuildPart, request: string): unknown {
  const read: (text: string) => { readonly inputs: never } = JSON.parse;
  return AFTER_BUILD_PARTS[part](read(request).inputs, { environment: runnerEnvironment() });
}

function afterBuildValue(request: string): unknown {
  const part = partOf(request);
  if (!isAfterBuildPart(part)) {
    throw new Error(`${part} is not a part computed after the build`);
  }
  return partValue(part, request);
}

export function computeAheadPart(request: string): unknown {
  const review = reviewInputsOf(request);
  if (review === undefined) {
    return partOf(request) === REUSE_PART
      ? computeReusePart(request)
      : { value: afterBuildValue(request) };
  }
  const { projectRoot, ...inputs } = review;
  return reviewPart(reviewRuleFindings(projectRoot, inputs));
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
