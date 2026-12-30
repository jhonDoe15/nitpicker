import type { Finding } from '../../static-checks/shared.mts';
import { fieldOf, fieldsOf, readFieldsOf } from '../../../../../shared/values/readers.mts';
import { evaluateBaselineExpansions } from '../../../../../shared/rules/baseline-expansion.mts';
import { evaluateTestRuntime } from '../../../../../shared/rules/test-runtime/evaluate.mts';

function entriesOf(report: unknown, key: string): Readonly<Record<string, unknown>>[] | undefined {
  const entries = fieldOf(report, key);
  return Array.isArray(entries) ? entries.map(readFieldsOf) : undefined;
}

export {
  evaluateBaselineExpansions as normalizeBaselineExpansions,
  evaluateTestRuntime as normalizeTestRuntime,
};
