import { globSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { type Fields, fieldsOf, listOf } from '../json/fields.mts';
import { isFile } from '../../shared/filesystem.mts';
import { containedPath } from '../../shared/paths/contained-path.mts';
import { importSpecifiers, reExportSpecifiers } from '../ci/graph/import-graph.mts';
import type { Environment } from '../../shared/processes/environment.mts';

export type GateCandidate = { readonly file: string; readonly flags: readonly string[] };
export type ListedCase = { readonly file: string; readonly name: string };
export type SuiteListings = {
  readonly baseline: readonly ListedCase[];
  readonly listed: Readonly<Record<string, readonly ListedCase[]>>;
};

export const SUITES = ['java', 'kotlin', 'python', 'go', 'rust'];
const E2E_NAME = '.e2e.test.';
export const TEST_FILES = [
  '{core,shared,languages,scripts}/**/*.test.{mjs,mts}',
  'evals/**/*.test.{mjs,mts}',
];
const FLAG_READ = /process\.env(?:\.|\[\s*['"])(NITPICKER_\w+?_E2E)\b/gu;

export function suiteFlag(language: string): string {
  return `NITPICKER_${language.toUpperCase()}_E2E`;
}

function flagsRead(text: string): string[] {
  return [...text.matchAll(FLAG_READ)].flatMap((match) => match.slice(1, 2));
}

export const TEST_FILE = /^(?:(?:core|shared|languages|scripts)\/|evals\/).*\.test\.m[jt]s$/u;

type Sources = {
  readonly read: (file: string) => string;
  readonly exists: (file: string) => boolean;
};

function resolved(file: string, specifiers: readonly string[], { exists }: Sources): string[] {
  return specifiers
    .map((specifier) => path.posix.normalize(path.posix.join(path.posix.dirname(file), specifier)))
    .filter(exists);
}

function withReExports(modules: readonly string[], sources: Sources): string[] {
  const found = new Set(modules);
  for (const module of found) {
    for (const exported of resolved(module, reExportSpecifiers(sources.read(module)), sources)) {
      found.add(exported);
    }
  }
  return [...found];
}

/**
 * The tests among `tests` that run in an end-to-end suite: `.e2e.test.` files and the files that
 * read a suite flag, directly or through a module they import. Paths are repository-relative.
 */
export function gateCandidatesOf(tests: readonly string[], sources: Sources): GateCandidate[] {
  return tests.toSorted().flatMap((file) => {
    const imported = resolved(file, importSpecifiers(sources.read(file)), sources);
    const modules = withReExports([file, ...imported], sources);
    const flags = [...new Set(modules.flatMap((module) => flagsRead(sources.read(module))))];
    return file.includes(E2E_NAME) || flags.length > 0 ? [{ file, flags: flags.toSorted() }] : [];
  });
}

export function gateCandidates(root: string): GateCandidate[] {
  const tests = globSync(TEST_FILES, { cwd: root }).map((file) => file.split(path.sep).join('/'));
  return gateCandidatesOf(tests, {
    read: (file) =>
      readFileSync(
        containedPath(path.resolve(root), file, {
          outside: (name) => `${name} is outside ${root}`,
        }),
        'utf8',
      ),
    exists: (file) => {
      const full = insideRoot(root, file);
      return full !== undefined && isFile(full);
    },
  });
}

function insideRoot(root: string, file: string): string | undefined {
  const full = path.resolve(root, file);
  const relative = path.relative(root, full);
  if (relative.startsWith('..') || path.isAbsolute(relative)) {
    return undefined;
  }
  return full;
}

export function suiteFiles(root: string, environment: Environment): string[] {
  const flags = SUITES.map(suiteFlag).filter((flag) => environment[flag] === '1');
  if (flags.length === 0) {
    return [];
  }
  const enabled = new Set(flags);
  return gateCandidates(root)
    .filter((candidate) => candidate.flags.some((flag) => enabled.has(flag)))
    .map(({ file }) => file);
}

export function caseId({ file, name }: ListedCase): string {
  return `${file} > ${name}`;
}

function gatingSuites(
  file: string,
  listed: SuiteListings['listed'],
  ungated: ReadonlySet<string>,
): string[] {
  return SUITES.filter((suite) =>
    (listed[suite] ?? []).some((entry) => entry.file === file && !ungated.has(caseId(entry))),
  );
}

function candidateProblems({ file, flags }: GateCandidate, suites: readonly string[]): string[] {
  const known = new Set(SUITES.map(suiteFlag));
  return [
    ...(suites.length === 1
      ? []
      : [`${file} is gated by ${suites.map(suiteFlag).join(' and ') || 'no suite flag'}`]),
    ...flags
      .filter((flag) => !known.has(flag))
      .map((flag) => `${file} reads ${flag}, which no suite sets`),
    ...flags
      .filter((flag) => known.has(flag) && !suites.map(suiteFlag).includes(flag))
      .map((flag) => `${file} reads ${flag} but does not list under it`),
  ];
}

export function classifyGates(
  candidates: readonly GateCandidate[],
  listings: SuiteListings,
): { problems: string[]; expected: Record<string, string[]> } {
  const ungated = new Set(listings.baseline.map(caseId));
  const gated = candidates.map(
    (candidate) => [candidate, gatingSuites(candidate.file, listings.listed, ungated)] as const,
  );
  const suitesOf = new Map(gated.map(([{ file }, suites]) => [file, suites]));
  const problems = gated.flatMap(([candidate, suites]) => candidateProblems(candidate, suites));
  const expected = Object.fromEntries(
    SUITES.map((suite) => [
      suite,
      (listings.listed[suite] ?? [])
        .filter(({ file }) => suitesOf.get(file)?.length === 1 && suitesOf.get(file)?.[0] === suite)
        .map(caseId)
        .toSorted(),
    ]),
  );
  return { problems, expected };
}

function workflowExpression(expression: string): string {
  return `\${{ ${expression} }}`;
}

const SHARD_OPTION = `--shard=${workflowExpression('matrix.shard')}/${workflowExpression('strategy.job-total')}`;

function runsAll(job: Fields | undefined, commands: readonly string[]): boolean {
  const text = listOf(job?.['steps'])
    .map((step) => fieldsOf(step)?.['run'])
    .map((run) => (typeof run === 'string' ? run : ''))
    .join('\n');
  return commands.every((command) => text.includes(command));
}

function checksBoth(job: Fields | undefined, jobs: readonly string[]): boolean {
  const results = Object.values(fieldsOf(fieldsOf(listOf(job?.['steps'])[0])?.['env']) ?? {});
  return (
    job !== undefined &&
    String(job['if']).includes('always()') &&
    jobs.every(
      (name) =>
        [job['needs']].flat().includes(name) &&
        results.includes(workflowExpression(`needs.${name}.result`)),
    )
  );
}

function jobNamed(jobs: Fields, name: string): Fields | undefined {
  return fieldsOf(jobs[name]);
}

export function workflowProblems(workflow: unknown, language: string): string[] {
  const shard = `${language}-shard`;
  const plan = `${language}-shard-plan`;
  const jobs = fieldsOf(fieldsOf(workflow)?.['jobs']) ?? {};
  const others = Object.keys(jobs).filter(
    (name) => ![shard, plan, 'changes', 'engine'].includes(name),
  );
  const aggregate =
    others.length === 1 && others[0] !== undefined ? jobNamed(jobs, others[0]) : undefined;
  return [
    ...(runsAll(jobNamed(jobs, shard), [`npm run test:${language} -- `, SHARD_OPTION])
      ? []
      : [`${shard} must run test:${language} with ${SHARD_OPTION}`]),
    ...(runsAll(jobNamed(jobs, plan), [
      `node scripts/test-shards/verify-e2e-shards.mts ${language}`,
    ])
      ? []
      : [`${plan} must run verify-e2e-shards.mts ${language}`]),
    ...(checksBoth(aggregate, [plan, shard])
      ? []
      : [`one aggregate job must always run, need ${plan} and ${shard} and check both results`]),
    ...(jobs['changes'] === undefined || checksBoth(aggregate, ['changes'])
      ? []
      : ['the aggregate job must also need changes and check its result']),
  ];
}

export function shardMatrix(workflow: unknown, language: string): number[] {
  const job = fieldsOf(fieldsOf(fieldsOf(workflow)?.['jobs'])?.[`${language}-shard`]);
  const matrix = fieldsOf(fieldsOf(job?.['strategy'])?.['matrix']);
  return listOf(matrix?.['shard']).filter((shard) => typeof shard === 'number');
}
