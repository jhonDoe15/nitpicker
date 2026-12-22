import { DESCRIPTORS } from '../../../languages/descriptors.mts';
import type { LanguageDescriptor } from '../../../languages/language-entry.mts';
import { typescriptRuntime } from '../../../languages/typescript-runtime.mts';

export const { mustMeetOnEditedLines } = typescriptRuntime;

const LANGUAGES: readonly LanguageDescriptor[] = Object.values(DESCRIPTORS);

type FindingFacts = { readonly tool?: string; readonly message?: string };

export function isStrictRule(rule: string, finding?: FindingFacts): boolean {
  return (
    typescriptRuntime.isTypescriptStrictRule(rule, finding) ||
    LANGUAGES.some((descriptor) => descriptor.isTouchedRule?.(rule, finding) === true)
  );
}
