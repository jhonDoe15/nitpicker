import type { FixOutcome, FixSettings } from './typed/fix-types.mts';
import { languageEntry } from '../languages/language-table.mts';

/** The fixer of a preset's language, which must be loaded first. */
export function languageFixer(preset: string | undefined): (settings: FixSettings) => FixOutcome {
  const entry = languageEntry(preset);
  if (entry === undefined) {
    throw new Error(`no language fixes the ${String(preset)} preset`);
  }
  return entry.fix;
}
