import { fieldOf, textOf } from '../../../../../shared/values/readers.mts';
import { addToGroup, smallest } from '../../../../../shared/lists/lists.mts';
import { areaOf } from '../rule-groups/finding-areas.mts';
import { isStyleFinding } from '../rule-groups/finding-order.mts';
import { type Advised, sentences } from './advice.mts';
import { type MutantRow, isMutant, mutantRows } from './mutant-row.mts';
import type { Place } from './places.mts';

type Row = Omit<MutantRow, 'label'> & { readonly labels: readonly string[] };

export type PlaceLine = { readonly text: string; readonly findings: number };

export type RenderedPlace = {
  readonly lines: readonly PlaceLine[];
  readonly told: ReadonlySet<string>;
};

export type RowOptions = {
  readonly told: ReadonlySet<string>;
  readonly mutantsInFull: boolean;
  readonly longest: number;
  readonly label: (text: string) => string;
};

const SIZE_RULE =
  /complexity|^function-(?:lines|statements|control-nesting)-limit$|^crap-score-limit$/iu;
const TEST_AREAS = new Set(['tests', 'coverage', 'mutation']);

function lineOf({ finding }: Advised): number[] {
  const line = fieldOf(finding['location'], 'line');
  return typeof line === 'number' ? [line] : [];
}

function plainRows(entries: readonly Advised[]): Row[] {
  const groups = new Map<string, Advised[]>();
  for (const entry of entries) {
    addToGroup(groups, `${entry.label}\0${entry.detail}`, entry);
  }
  return [...groups.values()].flatMap((group) =>
    group.slice(0, 1).map(({ detail, advice, label }) => ({
      lines: group.flatMap(lineOf),
      findings: group.length,
      text: detail,
      advice,
      labels: [label],
    })),
  );
}

function sizeRow(entries: readonly Advised[]): Row[] {
  if (entries.length < 2) {
    return plainRows(entries);
  }
  const texts = entries.map(({ detail, advice }) => sentences([detail, ...advice].join(' ')));
  return [
    {
      lines: entries.flatMap(lineOf),
      findings: entries.length,
      text: `Too big or too branchy; splitting it up helps with all of these: ${texts.map(([limit = '']) => limit).join(' ')}`,
      advice: [...new Set(texts.flatMap(([, ...rest]) => rest))],
      labels: [...new Set(entries.map(({ label }) => label))],
    },
  ];
}

function firstLine({ lines }: Row): number {
  return lines.length === 0 ? Infinity : smallest(lines);
}

function isSize({ finding }: Advised): boolean {
  return SIZE_RULE.test(textOf(finding.rule));
}

function codeRows(entries: readonly Advised[], inFunction: boolean): Row[] {
  const sized = new Set(inFunction ? entries.filter(isSize) : []);
  const bySizeLine = Map.groupBy(sized, (entry) => lineOf(entry)[0]);
  const others = entries.filter((entry) => !sized.has(entry));
  return [...[...bySizeLine.values()].flatMap(sizeRow), ...plainRows(others)].toSorted(
    (left, right) => firstLine(left) - firstLine(right),
  );
}

function lineList({ lines, span, findings }: Row): string {
  const distinct = [...new Set(lines)].filter((line) => line > 0).toSorted((a, b) => a - b);
  const [first] = distinct;
  if (span === true && first !== undefined && distinct.length > 1) {
    return `lines ${String(first)}-${String(distinct.at(-1))}: `;
  }
  if (distinct.length === 0) {
    return findings > 1 && span !== true ? `(${String(findings)} times) ` : '';
  }
  return `${distinct.length === 1 ? 'line' : 'lines'} ${distinct.join(', ')}: `;
}

function toldKey(label: string, sentence: string): string {
  return `${label}\0${sentence}`;
}

function wholeCharacters(cut: string): string {
  return cut.replace(/[\uD800-\uDBFF]$/u, '');
}

function toldKeys({ labels, advice }: Row): string[] {
  return labels.flatMap((label) => advice.map((sentence) => toldKey(label, sentence)));
}

function rowText(row: Row, { told, label, longest }: RowOptions): string {
  const fresh = row.advice.filter(
    (sentence) => !row.labels.some((name) => told.has(toldKey(name, sentence))),
  );
  const advice = row.text === '' && fresh.length === 0 ? row.advice.slice(0, 1) : fresh;
  const text = [row.text, ...advice].filter((part) => part !== '').join(' ');
  const shown =
    text.length > longest ? `${wholeCharacters(text.slice(0, longest))}… (cut short)` : text;
  return `${lineList(row)}${shown} ${label(`[${row.labels.join(', ')}]`)}`;
}

function section(title: string, rows: readonly Row[], options: RowOptions): RenderedPlace {
  const told = new Set(options.told);
  const indent = title === '' ? '' : '  ';
  const lines = rows.map((row) => {
    const text = rowText(row, { ...options, told });
    for (const key of toldKeys(row)) {
      told.add(key);
    }
    return { text: `${indent}${text}`, findings: row.findings };
  });
  const isTitled = title !== '' && rows.length > 0;
  return { lines: isTitled ? [{ text: title, findings: 0 }, ...lines] : lines, told };
}

function isAboutTests({ finding }: Advised): boolean {
  return TEST_AREAS.has(areaOf(finding.tool));
}

export function codeCount({ entries }: Place): number {
  return entries.filter((entry) => !(isAboutTests(entry) || isStyleFinding(entry.finding))).length;
}

export function renderedPlace({ entries, name }: Place, options: RowOptions): RenderedPlace {
  const tests = entries.filter(isAboutTests);
  const others = entries.filter((entry) => !isAboutTests(entry));
  const inFunction = name !== undefined;
  const mutants = mutantRows(tests.filter(isMutant), {
    inFull: options.mutantsInFull,
    inFunction,
  }).map(({ label, ...row }): Row => ({ ...row, labels: [label] }));
  const code = section(
    '',
    codeRows(
      others.filter(({ finding }) => !isStyleFinding(finding)),
      inFunction,
    ),
    options,
  );
  const testing = section(
    'Tests:',
    [...plainRows(tests.filter((entry) => !isMutant(entry))), ...mutants],
    { ...options, told: code.told },
  );
  const styling = section(
    'Style:',
    plainRows(others.filter(({ finding }) => isStyleFinding(finding))),
    { ...options, told: testing.told },
  );
  return { lines: [...code.lines, ...testing.lines, ...styling.lines], told: styling.told };
}
