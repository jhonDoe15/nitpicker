import { callUntyped, findingsOf } from '../../adapters/typed/java-values.mts';
import { reviewRuleFindings } from '../project-wide.mts';
import { computeReusePart, reviewPart } from './reuse-ahead.mts';
import { reviewInputsOf } from './reuse-request.mts';

export function computeAheadPart(request: string): unknown {
  const review = reviewInputsOf(request);
  if (review === undefined) {
    return computeReusePart(request);
  }
  const { projectRoot, ...inputs } = review;
  return reviewPart(findingsOf(callUntyped(reviewRuleFindings, projectRoot, inputs)));
}
