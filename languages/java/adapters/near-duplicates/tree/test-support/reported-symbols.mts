import { beforeAll } from 'vitest';
import { nearDuplicateFindings } from '../../../../../../shared/rules/near-duplicates/near-duplicates.mts';
import { javaParser, kotlinParser, type JvmParser } from '../../test-support/parse-jvm.mts';
import { present } from '../nodes.mts';

export function reportedSymbols(
  parse: JvmParser,
  files: Readonly<Record<string, string>>,
): (string | undefined)[] {
  const units = Object.entries(files).flatMap(([file, text]) => parse(text, file));
  return nearDuplicateFindings(units, { analyzerName: 'structure', isExcepted: () => false }).map(
    ({ symbol }) => symbol,
  );
}

type Files = Readonly<Record<string, string>>;

export function useReportedSymbols(): (files: Files) => (string | undefined)[] {
  let java: JvmParser | undefined;
  let kotlin: JvmParser | undefined;
  beforeAll(async () => {
    java = await javaParser();
    kotlin = await kotlinParser();
  });
  return (files) => {
    const isKotlin = Object.keys(files).some((file) => file.endsWith('.kt'));
    return reportedSymbols(present(isKotlin ? kotlin : java), files);
  };
}
