import path from 'node:path';
import { hash, metricFindings } from '../../../../shared/rules/finding-parts.mts';
import { mutantFindings } from '../../../../shared/rules/test-quality/mutation.mts';
import { RUST_MUTATION_ANALYZER_NAME } from '../../catalog/rust-config.mts';
import { projectRelative } from '../execution/project-paths.mts';
import type { MutantOutcome, MutationRun } from './cargo-mutants.mts';
import type { FindingRow } from '../rust-types.mts';

type Roots = {
  readonly projectRoot: string;
  readonly workspaceRoot: string;
  readonly lineOf: (file: string, line: number) => string;
  readonly generated?: ReadonlySet<string> | undefined;
};

const STATUSES: Readonly<Record<string, string>> = {
  MissedMutant: 'Survived',
  Timeout: 'Timeout',
  CaughtMutant: 'Killed',
};
const REPORTED = new Set(['Survived', 'Timeout']);
const GENRE_LABELS: Readonly<Record<string, string>> = {
  BinaryOperator: 'operator',
  UnaryOperator: 'operator',
  MatchArm: 'match arm',
  MatchArmGuard: 'match guard',
  StructField: 'struct field',
};

function labelOf({ genre, function: name }: MutantOutcome): string {
  if (genre === 'FnValue') {
    return name === undefined ? 'function body' : `body of ${name}`;
  }
  return GENRE_LABELS[genre] ?? genre;
}

function originalText(roots: Roots, file: string, mutant: MutantOutcome): string {
  if (mutant.line !== mutant.endLine) {
    return roots
      .lineOf(file, mutant.line)
      .slice(mutant.column - 1)
      .trim();
  }
  return roots.lineOf(file, mutant.line).slice(mutant.column - 1, mutant.endColumn - 1);
}

function neutralMutants(roots: Roots, mutants: readonly (MutantOutcome & { status: string })[]) {
  const counts = new Map<string, number>();
  return mutants.flatMap((mutant) => {
    const file = projectRelative(roots.projectRoot, path.resolve(roots.workspaceRoot, mutant.file));
    if (file === undefined) {
      return [];
    }
    const original = originalText(roots, file, mutant);
    const base = `${mutant.function ?? ''}|${mutant.genre}|${original}→${mutant.replacement}`;
    const group = JSON.stringify([mutant.status, file, base]);
    const occurrence = (counts.get(group) ?? 0) + 1;
    counts.set(group, occurrence);
    const text = roots.lineOf(file, mutant.line).trim();
    return [
      {
        path: file,
        identity: `${base}#${String(occurrence)}`,
        status: mutant.status,
        label: labelOf(mutant),
        line: mutant.line,
        column: mutant.column,
        ...(mutant.line === mutant.endLine ? { original } : {}),
        replacement: mutant.replacement,
        ...(mutant.function === undefined ? {} : { symbol: mutant.function }),
        ...(text === '' ? {} : { anchor: `${original}→${mutant.replacement}|${hash(text)}` }),
      },
    ];
  });
}

function baselineFailed(): FindingRow {
  return {
    tool: RUST_MUTATION_ANALYZER_NAME,
    rule: 'mutation-skipped',
    path: '.',
    identity: 'mutation-skipped:failing-tests',
    message:
      'Mutation testing skipped every mutant: the tests fail before any code is changed. Fix the tests and rerun.',
    classification: 'descriptive',
  };
}

function summaries(statuses: readonly string[]): FindingRow[] {
  const counts = Map.groupBy(statuses, (status) => status);
  return [...counts].flatMap(([status, entries]) =>
    metricFindings({
      analyzerName: RUST_MUTATION_ANALYZER_NAME,
      rule: 'mutation-summary',
      path: '.',
      identity: `status:${status}`,
      message: `${status} mutants`,
      metricName: status,
      value: entries.length,
      symbol: undefined,
      line: undefined,
    }),
  );
}

/**
 * Findings of a cargo-mutants run: each mutant on a changed line that no test caught (missed, or
 * timed out), one note when the tests already fail without a mutant, and a count per outcome.
 */
export function mutationFindings(run: MutationRun, roots: Roots): FindingRow[] {
  if (run.baseline === 'failed') {
    return [baselineFailed()];
  }
  const tested = run.mutants.flatMap((mutant) => {
    const status = STATUSES[mutant.summary];
    const file = projectRelative(roots.projectRoot, path.resolve(roots.workspaceRoot, mutant.file));
    return status === undefined || (file !== undefined && roots.generated?.has(file))
      ? []
      : [{ ...mutant, status }];
  });
  return [
    ...mutantFindings(
      neutralMutants(
        roots,
        tested.filter(({ status }) => REPORTED.has(status)),
      ),
      { tool: RUST_MUTATION_ANALYZER_NAME },
    ),
    ...summaries(tested.map(({ status }) => status)),
  ];
}
