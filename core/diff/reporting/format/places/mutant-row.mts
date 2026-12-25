import { RULE_IDS } from '../../../../../shared/policy.mts';
import { fieldOf, textOf } from '../../../../../shared/values/readers.mts';
import { singleLine } from '../text.mts';
import { type Advised, bodyOf, sentences } from './advice.mts';

const EXAMPLES = 3;
const LONGEST_EXAMPLE = 90;
const REPLACEMENT = /replacing (?<change>`.*?` with `.*?`(?: \(an empty string\))?)/su;
const DESCRIBED = /^Survived \w+: (?<change>.*?): no test fails/su;
const SURVIVORS_ADVICE = [
  'Assert the exact result, with a value at each boundary.',
  'If no input can tell a change apart, simplify the code.',
];

export type MutantRow = {
  readonly span?: true;
  readonly lines: readonly number[];
  readonly findings: number;
  readonly text: string;
  readonly advice: readonly string[];
  readonly label: string;
};

function lineOf({ finding }: Advised): number {
  return Number(fieldOf(finding['location'], 'line') ?? 0);
}

function changeOf({ finding }: Advised): string | undefined {
  const text = singleLine(finding.message);
  const match = REPLACEMENT.exec(text) ?? DESCRIBED.exec(text);
  const change = match?.groups?.['change'];
  return change === undefined || change.length > LONGEST_EXAMPLE ? undefined : change;
}

function examplesOf(mutants: readonly Advised[]): string {
  const shown = new Map<string, number>();
  for (const mutant of mutants) {
    const change = changeOf(mutant);
    if (change !== undefined && !shown.has(change)) {
      shown.set(change, lineOf(mutant));
    }
  }
  const examples = [...shown].slice(0, EXAMPLES);
  return examples.length === 0
    ? ''
    : `, for example ${examples.map(([change, line]) => `line ${String(line)} ${change}`).join('; ')}`;
}

function labelsOf(mutants: readonly Advised[]): string {
  return [...new Set(mutants.map(({ label }) => label))].join(', ');
}

function survivorRow(mutants: readonly Advised[]): MutantRow {
  return {
    span: true,
    lines: mutants.map(lineOf),
    findings: mutants.length,
    text: `${String(mutants.length)} changes to this code fail no test${examplesOf(mutants)}.`,
    advice: SURVIVORS_ADVICE,
    label: labelsOf(mutants),
  };
}

function unreachedRow(mutants: readonly Advised[]): MutantRow {
  return {
    span: true,
    lines: mutants.map(lineOf),
    findings: mutants.length,
    text: `No test runs this code (${String(mutants.length)} mutants).`,
    advice: ['Add a test that reaches it.'],
    label: labelsOf(mutants),
  };
}

function fullRow({ finding, label }: Advised): MutantRow {
  const [change = '', ...advice] = sentences(bodyOf(finding));
  return {
    lines: [lineOf({ finding, label, detail: '', advice })],
    findings: 1,
    text: change,
    advice,
    label,
  };
}

function hasRule({ finding }: Advised, rule: string): boolean {
  return textOf(finding.rule) === rule;
}

export function isSurvivor(entry: Advised): boolean {
  return hasRule(entry, RULE_IDS.mutantSurvived);
}

export function isMutant(entry: Advised): boolean {
  return isSurvivor(entry) || hasRule(entry, RULE_IDS.mutantNoCoverage);
}

function rowsOf(mutants: readonly Advised[], inFull: boolean): MutantRow[] {
  const sorted = mutants.toSorted((left, right) => lineOf(left) - lineOf(right));
  const survivors = sorted.filter(isSurvivor);
  const unreached = sorted.filter((mutant) => !isSurvivor(mutant));
  return [
    ...(inFull || survivors.length < 2 ? survivors.map(fullRow) : [survivorRow(survivors)]),
    ...(unreached.length < 2 ? unreached.map(fullRow) : [unreachedRow(unreached)]),
  ];
}

function symbolOf({ finding }: Advised): string {
  const { symbol } = finding;
  return symbol === undefined ? '' : textOf(symbol).replace(/\(.*$/su, '');
}

export function mutantRows(
  mutants: readonly Advised[],
  { inFull, inFunction }: { readonly inFull: boolean; readonly inFunction: boolean },
): MutantRow[] {
  if (inFunction) {
    return rowsOf(mutants, inFull);
  }
  return [...Map.groupBy(mutants, symbolOf)].flatMap(([symbol, own]) =>
    rowsOf(own, inFull).map((row) =>
      symbol === '' ? row : { ...row, text: `${symbol}: ${row.text}` },
    ),
  );
}
