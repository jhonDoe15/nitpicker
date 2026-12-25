import { nearDuplicateFindings } from '../../../../../../shared/rules/near-duplicates/near-duplicates.mts';
import type { JvmParser } from '../../test-support/parse-jvm.mts';

export function reportedSymbols(
  parse: JvmParser,
  files: Readonly<Record<string, string>>,
): (string | undefined)[] {
  const units = Object.entries(files).flatMap(([file, text]) => parse(text, file));
  return nearDuplicateFindings(units, { analyzerName: 'structure', isExcepted: () => false }).map(
    ({ symbol }) => symbol,
  );
}
