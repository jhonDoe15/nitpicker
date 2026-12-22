import { isJavaTouchedRule } from '../../../../languages/java/catalog/touched-rules.mts';
import { isPythonTouchedRule } from '../../../../languages/python/catalog/rules/touched-rules.mts';
import { isTypescriptStrictRule } from '../../../../languages/typescript/preset/strict-rules.mts';

export { mustMeetOnEditedLines } from '../../../../languages/typescript/preset/strict-rules.mts';

type FindingFacts = { readonly tool?: string; readonly message?: string };

export function isStrictRule(rule: string, finding?: FindingFacts): boolean {
  return (
    isTypescriptStrictRule(rule, finding) ||
    isJavaTouchedRule(rule, finding) ||
    isPythonTouchedRule(rule, finding)
  );
}
