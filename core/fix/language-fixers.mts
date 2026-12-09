import type { FixOutcome, FixSettings } from './typed/fix-types.mts';
import { languageEntry } from '../languages/language-table.mts';

/** The fixer of a preset whose language core loads on demand; undefined for the others. */
export function languageFixer(
  preset: string | undefined,
): ((settings: FixSettings) => FixOutcome) | undefined {
  return languageEntry(preset)?.fix;
}
