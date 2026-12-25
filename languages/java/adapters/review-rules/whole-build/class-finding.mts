import { TEST_ONLY_TOOL as COUPLING } from '../../../catalog/rules/review-rule-names.mts';
import { messageFields } from '../../../../../shared/policy.mts';
import { exceptionText } from '../../../../../shared/rules/exceptions.mts';
import type { JavaFinding } from '../../typed/java-values.mts';

export type ClassFinding = JavaFinding & { readonly location: { readonly line: number } };
type Reported = {
  readonly rule: string;
  readonly message: string;
  readonly values: Readonly<Record<string, string>>;
  readonly classification?: 'enforceable' | 'descriptive';
};

export function classFinding(
  {
    className,
    file,
    line,
  }: { readonly className: string; readonly file: string; readonly line: number },
  { rule, message, values, classification = 'enforceable' }: Reported,
): ClassFinding {
  return {
    tool: COUPLING,
    rule,
    path: file,
    identity: `class:${className}`,
    symbol: className,
    location: { line },
    ...messageFields(message, {
      name: className,
      ...values,
      exception: exceptionText(`${COUPLING}/${rule}`, file),
    }),
    classification,
  };
}
