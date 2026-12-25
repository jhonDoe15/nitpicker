import { callUntyped } from '../../../../../shared/values/boundaries/untyped-call.mts';
import { compareFindings as untypedCompare } from '../../../../../core/diff/comparison/compare.mts';
import { fieldOf, listOf } from '../../../../../shared/values/readers.mts';
import type { IngestedFinding } from '../../typed/ingest-types.mts';

export type TouchedCode = { changedLines: unknown; isStrictRule: unknown };

type Comparison = { newFindings: IngestedFinding[]; unchangedFindings: IngestedFinding[] };

function isFinding(value: unknown): value is IngestedFinding {
  return typeof value === 'object' && value !== null;
}

export function compareFindings(input: {
  baseFindings: readonly IngestedFinding[];
  headFindings: readonly IngestedFinding[];
  touchedCode: TouchedCode;
}): Comparison {
  const result = callUntyped(untypedCompare, { ...input, unknownOnBase: undefined });
  return {
    newFindings: listOf(fieldOf(result, 'newFindings')).filter(isFinding),
    unchangedFindings: listOf(fieldOf(result, 'unchangedFindings')).filter(isFinding),
  };
}
