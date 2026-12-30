import type { Finding } from '../../static-checks/shared.mts';
import { fieldOf, fieldsOf, readFieldsOf } from '../../../../../shared/values/readers.mts';
import { evaluateBaselineExpansions } from '../../../../../shared/rules/baseline-expansion.mts';
import {
  evaluateCoupling,
  type CouplingOptions,
} from '../../../preset/coupling/evaluate-coupling.mts';
import { evaluateTestRuntime } from '../../../../../shared/rules/test-runtime/evaluate.mts';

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

function entriesOf(report: unknown, key: string): Readonly<Record<string, unknown>>[] | undefined {
  const entries = fieldOf(report, key);
  return Array.isArray(entries) ? entries.map(readFieldsOf) : undefined;
}

export {
  evaluateBaselineExpansions as normalizeBaselineExpansions,
  evaluateTestRuntime as normalizeTestRuntime,
};
