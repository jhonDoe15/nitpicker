import { reference as java } from '../../languages/java/reference-source.mts';
import { reference as go } from '../../languages/go/reference-source.mts';
import { reference as python } from '../../languages/python/reference-source.mts';
import { reference as rust } from '../../languages/rust/reference-source.mts';
import { reference as typescript } from '../../languages/typescript/reference-source.mts';
import type { LanguageId } from '../../shared/languages/presets.mts';
import type { ReferenceSource } from './language-entry.mts';

/** The reference sources of the languages, in the order of the languages. */
export const REFERENCE_SOURCES = {
  typescript,
  java,
  python,
  go,
  rust,
} satisfies Readonly<Record<LanguageId, ReferenceSource>>;

const LIST: readonly ReferenceSource[] = Object.values(REFERENCE_SOURCES);

/** The rule entries of every language. */
export function languageRuleEntries(): Readonly<Record<string, unknown>>[] {
  return LIST.flatMap(({ ruleEntries }) => ruleEntries?.() ?? []);
}

/** The fix recipes of every language. */
export function languageRecipes(): unknown[] {
  return LIST.flatMap(({ recipes }) => recipes ?? []);
}
