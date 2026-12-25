import { DESCRIPTORS } from '../../languages/descriptors.mts';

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
