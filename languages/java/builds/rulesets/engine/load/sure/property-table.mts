import { readFileSync } from 'node:fs';

type RuleProperties = {
  readonly category: string;
  readonly properties: Readonly<Record<string, string>>;
};
type PropertyTable = {
  readonly version: string;
  readonly rules: Readonly<Record<string, RuleProperties>>;
};

export const PROPERTY_TABLE_FILE = new URL('./pmd-properties.json', import.meta.url);

const parseTable: (text: string) => PropertyTable = JSON.parse;

/**
 * The rules of the pinned PMD and what each of their properties accepts: `any` text, a `pattern` (a
 * valid Java regular expression), a range such as `1..100`, or the accepted words joined with `|`.
 */
export function propertyTable(): PropertyTable {
  return parseTable(readFileSync(PROPERTY_TABLE_FILE, 'utf8'));
}
