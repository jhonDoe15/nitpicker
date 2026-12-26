import { committedFiles } from '../../../../shared/hygiene/tracked-files.mts';
import { repositoryPath } from '../paths.mts';
import { readBlobTexts } from '../repository/blobs.mts';
import { runGit } from '../repository/command.mts';
import { RENAME_DETECTION, RENAME_LIMIT_SETTING } from './changes.mts';
import { removedTestTargetsOf } from './test-removal/targets.mts';
import { typescriptRuntime } from '../../../languages/typescript-runtime.mts';
import { present } from '../../../../shared/near-duplicates/tree/nodes.mts';

const NUL = String.fromCodePoint(0);
const NUMSTAT_ENTRY = new RegExp(
  `(\\d+|-)\\t(\\d+|-)\\t(?:${NUL}([^${NUL}]*)${NUL})?([^${NUL}]+)${NUL}`,
  'gu',
);

const TEST_FILE = new RegExp(
  [
    String.raw`(?:^|/)(?:tests?|__tests__|specs?)/`,
    String.raw`\.(?:test|spec)\.[cm]?[jt]sx?$`,
    String.raw`(?:^|/)test_[^/]*\.py$`,
    String.raw`_test\.py$`,
    String.raw`(?:^|/)conftest\.py$`,
    String.raw`(?:Tests?|IT|Spec)\.(?:java|kt|kts|groovy|scala)$`,
  ].join('|'),
  'u',
);

const PARSEABLE_TEST_FILE = /\.[cm]?[jt]sx?$/u;

export function isTestFile(file: string): boolean {
  return TEST_FILE.test(file);
}

export type NumstatEntry = {
  readonly added: number;
  readonly removed: number;
  readonly file: string;
  readonly baseFile?: string;
};

export function parseNumstat(output: string): NumstatEntry[] {
  return [...output.matchAll(NUMSTAT_ENTRY)].map(([, added, removed, baseFile, file]) => ({
    added: Number(added),
    removed: Number(removed),
    file: present(file),
    ...(baseFile === undefined ? {} : { baseFile }),
  }));
}

export type CaseCounts = { readonly base: number; readonly head: number };

export function removesTest(
  { added, removed, file }: NumstatEntry,
  cases: CaseCounts | undefined,
): boolean {
  if (!isTestFile(file)) {
    return false;
  }
  return cases ? cases.head < cases.base : Number.isFinite(removed) && removed > added;
}

type DiffRange = {
  readonly repositoryRoot: string;
  readonly mergeBaseSha: string;
  readonly headSha: string;
  readonly projectRelativePath: string;
  readonly baseProjectRelativePath?: string;
};

export function readRemovesTests(range: DiffRange): boolean {
  return readRemovedTestEntries(range).length > 0;
}

export type TestRemoval = {
  readonly testsRemoved: boolean;
  readonly removedTestTargets: ReadonlySet<string> | undefined;
};

export function readTestRemoval(range: DiffRange): TestRemoval {
  const removed = readRemovedTestEntries(range).map(({ file, baseFile }) => baseFile ?? file);
  if (removed.length === 0) {
    return { testsRemoved: false, removedTestTargets: undefined };
  }
  const prefix = `${range.mergeBaseSha}:`;
  const baseProject = repositoryPath(range.baseProjectRelativePath ?? range.projectRelativePath);
  return {
    testsRemoved: true,
    removedTestTargets: removedTestTargetsOf(removed, {
      project: baseProject,
      files: new Set(committedFiles(range.repositoryRoot, range.mergeBaseSha)),
      read: (files) => {
        const blobs = readBlobTexts(
          range.repositoryRoot,
          files.map((file) => `${prefix}${file}`),
        );
        return new Map([...blobs].map(([spec, text]) => [spec.slice(prefix.length), text]));
      },
    }),
  };
}

function baseSpec(range: DiffRange, { file, baseFile }: NumstatEntry): string {
  return `${range.mergeBaseSha}:${baseFile ?? file}`;
}

function headSpec(range: DiffRange, { file }: NumstatEntry): string {
  return `${range.headSha}:${file}`;
}

function caseCountsOf(
  range: DiffRange,
  entry: NumstatEntry,
  texts: ReadonlyMap<string, string>,
): CaseCounts | undefined {
  const base = texts.get(baseSpec(range, entry));
  const head = texts.get(headSpec(range, entry));
  if (base === undefined || head === undefined) {
    return undefined;
  }
  return {
    base: typescriptRuntime.testCallsOf(entry.file, base).length,
    head: typescriptRuntime.testCallsOf(entry.file, head).length,
  };
}

function readRemovedTestEntries(range: DiffRange): NumstatEntry[] {
  const tests = readNumstat(range).filter(({ file }) => isTestFile(file));
  const parseable = new Set(tests.filter(({ file }) => PARSEABLE_TEST_FILE.test(file)));
  const texts = readBlobTexts(
    range.repositoryRoot,
    [...parseable].flatMap((entry) => [baseSpec(range, entry), headSpec(range, entry)]),
  );
  return tests.filter((entry) =>
    removesTest(entry, parseable.has(entry) ? caseCountsOf(range, entry, texts) : undefined),
  );
}

function readNumstat({
  repositoryRoot,
  mergeBaseSha,
  headSha,
  projectRelativePath,
  baseProjectRelativePath = projectRelativePath,
}: DiffRange): NumstatEntry[] {
  const output = runGit(repositoryRoot, [
    '-c',
    'core.quotePath=false',
    '-c',
    RENAME_LIMIT_SETTING,
    '--literal-pathspecs',
    'diff',
    '--numstat',
    '-z',
    RENAME_DETECTION,
    '--no-color',
    '--no-ext-diff',
    `${mergeBaseSha}...${headSha}`,
    '--',
    ...new Set([projectRelativePath, baseProjectRelativePath]),
  ]);
  return parseNumstat(output);
}
