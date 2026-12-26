import path from 'node:path';
import { TESTS_FAILED_RULE, testsFailHeadline } from '../../../../shared/rules/finding-parts.mts';
import { failingTestEntries } from '../../../../shared/rules/failing-tests/failing-tests.mts';
import { slowTestFindings } from '../../../../shared/rules/slow-tests/slow-test-finding.mts';
import { projectRelative } from '../execution/project-paths.mts';
import type { TestRun } from './cargo-tests.mts';
import type { TestResult } from './test-results.mts';
import type { FindingRow, RustSource } from '../rust-types.mts';

type Run = {
  readonly projectRoot: string;
  readonly workspaceRoot: string;
  readonly snapshot: string;
  readonly testSeconds?: unknown;
};

const TESTS_TOOL = 'tests';
const SLOW_TEST_TOOL = 'test-runtime';
const NO_TESTS_RULE = 'no-tests-ran';
const LISTED_TESTS = 20;
const OUTPUT_LINES = 8;
const PANIC = /panicked at (?<file>[^\s:]+\.rs):(?<line>\d+):\d+:?\n?(?<message>.*)/u;
const INTEGRATION_FOLDER = 'tests';
const DECLARATION = /^\s*(?:pub\s+)?(?:async\s+)?fn\s+(?<name>\w+)\s*\(/u;

function meaningful(output: string): string[] {
  return output
    .split(/\r?\n/u)
    .map((line) => line.trimEnd())
    .filter((line) => line.trim() !== '' && !line.startsWith('note: run with `RUST_BACKTRACE'));
}

type PanicGroups = { readonly [key: string]: string };

function panicPlace(run: Run, panic: PanicGroups | undefined): object | undefined {
  if (panic === undefined) {
    return undefined;
  }
  const absolute = path.resolve(run.workspaceRoot, String(panic['file']));
  return { file: projectRelative(run.projectRoot, absolute), line: Number(panic['line']) };
}

function failureEntry(run: Run, { name, output = '' }: TestResult): object {
  const panic = PANIC.exec(output)?.groups;
  const message = panic?.['message']?.trim() || meaningful(output)[0];
  return {
    name,
    ...panicPlace(run, panic),
    ...(message === undefined ? {} : { message }),
  };
}

function baseListing(failed: readonly TestResult[]): string[] {
  const shown = failed.slice(0, LISTED_TESTS).flatMap(({ name, output = '' }) => [
    `  ${name}`,
    ...meaningful(output)
      .slice(0, OUTPUT_LINES)
      .map((line) => `    ${line}`),
  ]);
  const more = failed.length - LISTED_TESTS;
  return more > 0 ? [...shown, `  and ${String(more)} more`] : shown;
}

function failedMessage(run: Run, failed: readonly TestResult[]): string {
  if (run.snapshot === 'base') {
    return [
      'Tests fail in the base snapshot. Make each failing test pass:',
      ...baseListing(failed),
      'The other checks ran as usual; coverage comes from the tests that ran.',
    ].join('\n');
  }
  const consequence = 'the other checks ran, and coverage comes from the tests that ran';
  return [
    testsFailHeadline(failed.length, consequence),
    ...failingTestEntries(failed.map((test) => failureEntry(run, test))),
  ].join('\n');
}

function pathScore(file: string, hints: readonly string[]): number {
  const parts = new Set(file.replace(/\.rs$/u, '').split('/'));
  return hints.filter((hint) => parts.has(hint)).length;
}

type Place = { readonly path: string; readonly line: number };

function declaredFunctions(sources: readonly RustSource[]): ReadonlyMap<string, readonly Place[]> {
  const places = sources.flatMap(({ path: file, text }) => {
    const first = new Map<string, Place>();
    for (const [index, line] of text.split(/\r?\n/u).entries()) {
      const name = DECLARATION.exec(line)?.groups?.['name'];
      if (name !== undefined && !first.has(name)) {
        first.set(name, { path: file, line: index + 1 });
      }
    }
    return [...first].map(([name, place]) => ({ name, place }));
  });
  const byName = Map.groupBy(places, ({ name }) => name);
  return new Map([...byName].map(([name, found]) => [name, found.map(({ place }) => place)]));
}

function testFunction(
  declared: ReadonlyMap<string, readonly Place[]>,
  { name, binary }: TestResult,
): Place | undefined {
  const hints = [...name.split('::').slice(0, -1), ...(binary ?? '').split(/::|\//u).slice(1)];
  const candidates = declared.get(name.replace(/^.*::/u, '')) ?? [];
  return candidates.reduce<Place | undefined>(
    (best, candidate) =>
      best === undefined || pathScore(candidate.path, hints) > pathScore(best.path, hints)
        ? candidate
        : best,
    undefined,
  );
}

function slowFindings(run: Run, tests: readonly TestResult[], sources: readonly RustSource[]) {
  if (run.snapshot === 'base') {
    return [];
  }
  const declared = declaredFunctions(sources);
  return tests.flatMap((test) => {
    const { name, outcome, seconds } = test;
    const located =
      outcome === 'passed' && seconds !== undefined ? testFunction(declared, test) : undefined;
    return located === undefined || seconds === undefined
      ? []
      : slowTestFindings({
          tool: SLOW_TEST_TOOL,
          language: 'rust',
          test: { ...located, name, identity: `test:${located.path}::${name}`, seconds },
          integration: located.path.split('/').includes(INTEGRATION_FOLDER),
          limits: run.testSeconds,
        });
  });
}

/**
 * Findings of the test run: the failing tests (one finding that lists them), a run in which no
 * test ran though the crate has functions, and, when cargo-nextest timed each test, the tests over
 * the unit or integration limit.
 */
export function testFindings(
  run: Run,
  { testRun, sources }: { testRun: TestRun; sources: readonly RustSource[] },
): FindingRow[] {
  const failed = testRun.tests.filter(({ outcome }) => outcome === 'failed');
  const ran = testRun.tests.some(({ outcome }) => outcome !== 'ignored');
  return [
    ...(failed.length === 0
      ? []
      : [
          {
            tool: TESTS_TOOL,
            rule: TESTS_FAILED_RULE,
            path: '.',
            identity: TESTS_FAILED_RULE,
            message: failedMessage(run, failed),
            classification: 'tool-error',
          },
        ]),
    ...(ran || !testRun.built || testRun.coverage === undefined
      ? []
      : [
          {
            tool: TESTS_TOOL,
            rule: NO_TESTS_RULE,
            path: '.',
            identity: NO_TESTS_RULE,
            message:
              'No tests ran. Keep the project tests, or restore the ones this change removed.',
            classification: 'enforceable',
          },
        ]),
    ...slowFindings(
      run,
      testRun.tests,
      sources.filter(({ test, testLines }) => test || testLines.length > 0),
    ),
  ];
}
