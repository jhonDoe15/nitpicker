import { PER_TEST_START_RULE } from '../../../../catalog/kotlin/rules/review-rule-names.mts';
import { integrationTestFiles } from '../../../../messages/isolation/unit-tests.mts';
import { compareText as untypedCompareText } from '../../../../../../shared/paths/path-order.mts';
import { lineOf } from '../../scan/kotlin-source.mts';
import { kotlinFiles } from '../../rules/kotlin-suppressions.mts';
import type { FindingFactory, ReviewFinding } from '../typed/review-finding-types.mts';
import { coroutineReports } from './coroutines/coroutine-reports.mts';
import { discoverSuites, testBodies, scanTestFile } from './discovery/test-units.mts';
import { globalStateReports } from './global-state/global-state.mts';
import { honestyReports } from './honesty/honesty-reports.mts';
import { isolationReports } from './isolation/isolation.mts';
import { floatEqualityReports } from './floats/float-equality.mts';
import { projectFlags } from './project-flags.mts';
import { PER_TEST_START_MESSAGE, perTestStarts } from './setup/per-test-starts.mts';
import { sharedStateReports } from './shared-state/shared-state.mts';
import type { TestScanned } from './typed/discovery-types.mts';
import type { ProjectFlags, Report, ScannedFile } from './typed/report-types.mts';
import { readText } from './typed/read-text.mts';

const CONTEXT_MARKERS = new RegExp(
  [
    'setMain|coroutineTestScope|testCoroutineDispatcher|typealias|ProjectConfig',
    String.raw`fun\s+delay\b|annotation\s+class|const\s+val`,
  ].join('|'),
  'u',
);

const compareText: (left: string, right: string) => number = untypedCompareText;
const sourceFiles: (projectRoot: string, root: string) => string[] = kotlinFiles;

function filesUnder(projectRoot: string, roots: readonly string[]): string[] {
  return [...new Set(roots.flatMap((root) => sourceFiles(projectRoot, root)))].toSorted(
    compareText,
  );
}

type ScanOptions = { keep?: (text: string) => boolean; assertionNames?: string[] };

function scannedFiles(
  projectRoot: string,
  files: string[],
  { keep, assertionNames = [] }: ScanOptions = {},
): ScannedFile[] {
  return files.flatMap((file) => {
    const text = readText(projectRoot, file) ?? '';
    const scanned =
      keep === undefined || keep(text) ? scanTestFile(text, assertionNames) : undefined;
    return scanned === undefined ? [] : [{ file, scanned }];
  });
}

export function fileReports(
  scanned: TestScanned,
  project: ProjectFlags,
  options: { network: boolean } = { network: true },
): Report[] {
  const suites = discoverSuites(scanned);
  return [
    ...honestyReports(scanned, suites, project),
    ...coroutineReports(scanned, suites, project),
    ...floatEqualityReports(scanned, suites),
    ...globalStateReports(scanned, suites),
    ...isolationReports(scanned, {
      ...options,
      tests: testBodies(scanned, suites).map(({ body }) => body),
    }),
    ...sharedStateReports(scanned, suites, project),
    ...perTestStarts(scanned, suites).map((entry) => ({
      ...entry,
      rule: PER_TEST_START_RULE,
      message: PER_TEST_START_MESSAGE,
    })),
  ].toSorted((left, right) => left.offset - right.offset);
}

type HonestyOptions = {
  projectRoot: string;
  testRoots?: string[];
  contextRoots?: string[];
  assertionNames?: string[];
  finding: FindingFactory;
};

export function testHonestyFindings({
  projectRoot,
  testRoots = [],
  contextRoots = [],
  assertionNames = [],
  finding,
}: HonestyOptions): ReviewFinding[] {
  const testFiles = filesUnder(projectRoot, testRoots);
  const own = new Set(testFiles);
  const files = scannedFiles(projectRoot, testFiles, { assertionNames });
  const others = filesUnder(projectRoot, contextRoots).filter((file) => !own.has(file));
  const context = scannedFiles(projectRoot, others, { keep: (text) => CONTEXT_MARKERS.test(text) });
  const project = projectFlags([...files, ...context]);
  const isIntegration = integrationTestFiles(projectRoot, testRoots);
  return files.flatMap(({ file, scanned }) =>
    fileReports(scanned, project, { network: !isIntegration(file) }).map((report) =>
      finding({
        rule: report.rule,
        file,
        line: lineOf(scanned, report.offset),
        symbol: report.symbol,
        key: report.key,
        message: report.message,
      }),
    ),
  );
}
