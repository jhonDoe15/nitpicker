import { readFileSync } from 'node:fs';
import { HYGIENE_RULE_IDS } from '../../project-rules/hygiene-rules.mts';
import { pathInside } from '../../filesystem.mts';
import { isTestPath } from '../limits/request-bound.mts';
import { exceptionHint } from '../rules.mts';
import type { RepositoryContext } from '../check-types.mts';
import type { Finding } from '../../values/findings.mts';
import { LAYERS, readLayers, TEST_LAYERS_VARIABLE, type LayerCoverage } from './layer-reports.mts';

const RULE = HYGIENE_RULE_IDS.onlyEndToEndCovered;
const SUPPORT_FOLDER = /(?:^|\/)test-(?:support|utils|helpers)\//u;
const SHOWN_RANGES = 5;
const END_TO_END = 'end-to-end';
const LOWER_LAYERS = LAYERS.filter((layer) => layer !== END_TO_END);

function contentOf(root: string, file: string): string | undefined {
  const filePath = pathInside(root, file);
  if (filePath === undefined) {
    return undefined;
  }
  try {
    return readFileSync(filePath, 'utf8');
  } catch {
    return undefined;
  }
}

function untouched(file: string, { projectRoot, baselineRoot }: RepositoryContext): boolean {
  if (baselineRoot === undefined) {
    return false;
  }
  const base = contentOf(baselineRoot, file);
  return base !== undefined && base === contentOf(projectRoot, file);
}

function onlyEndToEnd(
  file: string,
  endToEnd: ReadonlySet<number>,
  lower: readonly LayerCoverage[],
): number[] {
  const measured = lower.flatMap((coverage) => coverage.get(file) ?? []);
  return [...endToEnd]
    .filter(
      (line) =>
        measured.some((lines) => lines.measured.has(line)) &&
        !measured.some((lines) => lines.ran.has(line)),
    )
    .sort((left, right) => left - right);
}

function ranges(lines: readonly number[]): string {
  const spans: [number, number][] = [];
  for (const line of lines) {
    const last = spans.at(-1);
    if (last !== undefined && line === last[1] + 1) {
      last[1] = line;
    } else {
      spans.push([line, line]);
    }
  }
  const shown = spans
    .slice(0, SHOWN_RANGES)
    .map(([from, to]) => (from === to ? String(from) : `${String(from)}-${String(to)}`));
  return `${shown.join(', ')}${spans.length > SHOWN_RANGES ? ', ...' : ''}`;
}

function message(file: string, lines: readonly number[]): string {
  const count = lines.length === 1 ? '1 line' : `${String(lines.length)} lines`;
  return `${file}: ${count} (${ranges(lines)}) run only under end-to-end tests. A failure there shows up late and is slow to find. Cover them with a unit or integration test where one can check the same behaviour. ${exceptionHint(RULE, file)}`;
}

export function endToEndOnlyFindings(tool: string, context: RepositoryContext): Finding[] {
  const { projectRoot, files, testLayers } = context;
  if (testLayers === undefined) {
    return [];
  }
  const { folder, liveRoot } = testLayers;
  const layers = readLayers(folder, { projectRoot, liveRoot }, files);
  const endToEnd = layers.get(END_TO_END);
  const lower = LOWER_LAYERS.flatMap((layer) => layers.get(layer) ?? []);
  if (endToEnd === undefined || lower.length === 0) {
    return [
      {
        tool,
        rule: RULE,
        path: '.',
        identity: 'test-layers:incomplete',
        message: `${TEST_LAYERS_VARIABLE} needs coverage reports in end-to-end/ and in unit/ or integration/ under ${folder}; nothing was compared.`,
        classification: 'descriptive',
      },
    ];
  }
  return [...endToEnd]
    .filter(([file]) => !(isTestPath(file) || SUPPORT_FOLDER.test(file)))
    .filter(([file]) => !untouched(file, context))
    .flatMap(([file, { ran }]) => {
      const lines = onlyEndToEnd(file, ran, lower);
      const [first] = lines;
      return first === undefined
        ? []
        : [
            {
              tool,
              rule: RULE,
              path: file,
              identity: `file:${file}|only-end-to-end`,
              message: message(file, lines),
              classification: 'descriptive',
              location: { line: first },
            },
          ];
    })
    .sort((left, right) => left.path.localeCompare(right.path));
}
