import type { Finding } from '../../static-checks/shared.mts';
import { fieldOf, fieldsOf, readFieldsOf } from '../../../../../shared/values/readers.mts';
import { evaluateBaselineExpansions } from '../../../../../shared/rules/baseline-expansion.mts';
import {
  evaluateCoupling,
  type CouplingOptions,
} from '../../../preset/coupling/evaluate-coupling.mts';
import { evaluateTestRuntime } from '../../../../../shared/rules/test-runtime/evaluate.mts';
import { withDomainHint } from './domain-hint/domain-hint.mts';
import { evaluateStructure } from '../../../../../shared/rules/structure.mts';

const STRUCTURE_HINTS = {
  lines:
    'Nested functions count: move inner functions to module level, passing what they close over as one object.',
};

export function normalizeCoupling(
  report: unknown,
  analyzerName: string,
  options: CouplingOptions = {},
): Finding[] {
  return evaluateCoupling(
    {
      ...fieldsOf(report),
      modules: entriesOf(report, 'modules')?.map(({ source, ...metrics }) => ({
        file: source,
        ...metrics,
      })),
    },
    analyzerName,
    options,
  );
}

export function normalizeStructure(
  report: unknown,
  analyzerName: string,
  sourceRoots: readonly string[] = [],
): Finding[] {
  return evaluateStructure(
    {
      ...fieldsOf(report),
      functions: entriesOf(report, 'functions')?.map(({ source, function: name, ...metrics }) => ({
        file: source,
        name,
        numberedAmongSameSource: true,
        ...metrics,
      })),
      classes: entriesOf(report, 'classes')?.map(({ source, class: name, ...metrics }) => ({
        file: source,
        name,
        ...metrics,
      })),
    },
    analyzerName,
    { hints: STRUCTURE_HINTS },
  ).map(withDomainHint(sourceRoots));
}

function entriesOf(report: unknown, key: string): Readonly<Record<string, unknown>>[] | undefined {
  const entries = fieldOf(report, key);
  return Array.isArray(entries) ? entries.map(readFieldsOf) : undefined;
}

export {
  evaluateBaselineExpansions as normalizeBaselineExpansions,
  evaluateTestRuntime as normalizeTestRuntime,
};
