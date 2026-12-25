import { readFileSync } from 'node:fs';
import path from 'node:path';
import { normalizeStructure } from '../../../../../adapters/quality-areas/reporting/repository.mts';
import { withJavascriptOracle } from '../../../../../../../shared/engine/notices/javascript-oracle.mts';
import { analyzeProductionFiles } from '../../../analyze.mts';

export type Reader = 'engine' | 'node';
type Marked = Readonly<Record<string, readonly string[]>>;

const MARK = /\/\/ reported (?<figure>\d+)$/u;
const FIGURE = / (?:has|nests control flow) (?<figure>\d+)/u;

export function casesOf(name: string): Map<string, string> {
  const text = readFileSync(path.join(import.meta.dirname, '../cases', `${name}.txt`), 'utf8');
  const sections = text.split(/^## /mu).slice(1);
  return new Map(
    sections.map((section) => {
      const end = section.indexOf('\n');
      return [section.slice(0, end), section.slice(end + 1)];
    }),
  );
}

export function filesOf(cases: ReadonlyMap<string, string>): Record<string, string> {
  return Object.fromEntries([...cases].map(([file, text]) => [`src/${file}`, text]));
}

export function markedLines(cases: ReadonlyMap<string, string>): Marked {
  return Object.fromEntries(
    [...cases].map(([file, text]) => [
      file,
      text.split('\n').flatMap((line, index) => {
        const figure = MARK.exec(line)?.groups?.['figure'];
        return figure === undefined ? [] : [`line ${String(index + 1)}: ${figure}`];
      }),
    ]),
  );
}

function analysisOf(root: string, reader: Reader): unknown {
  function read(environment: NodeJS.ProcessEnv): unknown {
    return analyzeProductionFiles(path.join(root, 'src'), 'src', { environment });
  }
  return reader === 'engine'
    ? read({ ...process.env, NITPICKER_STRUCTURE_ENGINE: 'required' })
    : withJavascriptOracle(() => read(process.env));
}

export function reportedLines(
  root: string,
  { rule, reader, files }: { rule: string; reader: Reader; files: Iterable<string> },
): Marked {
  const findings = normalizeStructure(analysisOf(root, reader), 'structure').filter(
    (finding) => finding.rule === rule,
  );
  const byPath = Map.groupBy(findings, (finding) => finding.path);
  return Object.fromEntries(
    [...files].map((file) => [
      file,
      (byPath.get(`src/${file}`) ?? [])
        .toSorted((left, right) => Number(left.location?.line) - Number(right.location?.line))
        .map(({ location, message }) => {
          const figure = FIGURE.exec(message)?.groups?.['figure'];
          return `line ${String(location?.line)}: ${String(figure)}`;
        }),
    ]),
  );
}
