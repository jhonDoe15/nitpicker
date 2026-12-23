import { validateExceptions as untypedValidateExceptions } from '../../../shared/exceptions/validation.mts';
import { canonicalRule as untypedCanonicalRule } from '../../../shared/exceptions/rule-names.mts';
import { RULES as untypedRules } from '../../../shared/policy.mts';
import {
  didYouMean as untypedDidYouMean,
  suggestionOrAllowed as untypedSuggestionOrAllowed,
} from '../../../shared/messages/closest-match.mts';
import { DESCRIPTORS } from '../../languages/descriptors.mts';

export { isNonEmptyString } from '../../../shared/config.mts';

export const validateExceptions: (exceptions: unknown, name: string, options: object) => void =
  untypedValidateExceptions;

export const canonicalRule: (rule: string) => string = untypedCanonicalRule;

export const RULES: readonly { readonly id: string }[] = untypedRules;

export const didYouMean: (input: string, candidates: readonly string[]) => string =
  untypedDidYouMean;

export const suggestionOrAllowed: (
  input: string,
  candidates: readonly string[],
  allowedLabel?: string,
) => string = untypedSuggestionOrAllowed;

export const stylingApproaches: readonly string[] =
  DESCRIPTORS.typescript.settings.stylingApproaches;

export const i18nRuleIds: readonly string[] = DESCRIPTORS.typescript.settings.i18nRuleIds;

export function validateEntries(
  entries: readonly unknown[],
  name: string,
  validate: (entry: unknown, label: string) => void,
): void {
  for (const [index, entry] of entries.entries()) {
    validate(entry, `${name}[${String(index)}]`);
  }
}
