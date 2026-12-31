import { copyFileSync, existsSync, mkdirSync, readdirSync, readFileSync, statSync } from 'node:fs';
import path from 'node:path';
import { TEST_RESULTS_DIRECTORY } from '../../adapters/test-times/slow-tests.mts';
import { pitTests, suiteNameOf, testReportDirectories } from '../maven-tests.mts';
import { freshReports } from '../../builds/test-failures.mts';
import { childrenNamed, parseXml } from '../../../../shared/ingest/report-records.mts';

type IsArchunit = (name: string) => boolean;
type ReportFolders = Parameters<typeof testReportDirectories>[0];
type ResultsCopy = {
  readonly module: ReportFolders;
  readonly reportDir: string;
  readonly since: number;
  readonly isArchunit: IsArchunit;
};
type TestngCheck = {
  readonly module: ReportFolders & {
    readonly basedir: string;
    readonly testOutputDirectory: string;
  };
  readonly since: number;
  readonly isArchunit: IsArchunit;
  readonly testRuntime: readonly string[];
};

const TESTNG_JAR = /^testng-\d.*\.jar$/u;
const PLATFORM_ENGINE_JAR = /^junit-platform-engine-.+\.jar$/u;
const TESTNG_ENGINE_JAR = /^testng-engine-.+\.jar$/u;
const REDIRECTED_OUTPUT = /^(.+)-output\.txt$/u;
const CONTAINERS_FILE = 'nitpicker-containers.json';

function copyReports(reports: readonly string[], target: string): void {
  if (reports.length === 0) {
    return;
  }
  mkdirSync(target, { recursive: true });
  for (const report of reports) {
    copyFileSync(report, path.join(target, path.basename(report)));
  }
}

function freshOutputs(directory: string, since: number, isArchunit: IsArchunit): string[] {
  return existsSync(directory)
    ? readdirSync(directory)
        .filter((name) => {
          const suite = REDIRECTED_OUTPUT.exec(name)?.[1];
          return suite !== undefined && !isArchunit(suite);
        })
        .map((name) => path.join(directory, name))
        .filter((file) => statSync(file).mtimeMs >= since)
    : [];
}

export function copyTestResults({ module, reportDir, since, isArchunit }: ResultsCopy): void {
  for (const [task, directory] of testReportDirectories(module)) {
    copyReports(
      [
        ...freshReports(directory, since).filter((report) => !isArchunit(suiteNameOf(report))),
        ...freshOutputs(directory, since, isArchunit),
        ...[path.join(directory, CONTAINERS_FILE)].filter((file) => existsSync(file)),
      ],
      path.join(reportDir, TEST_RESULTS_DIRECTORY, task),
    );
  }
}

function platformHidesTestng(testRuntime: readonly string[]): boolean {
  const names = testRuntime.map((entry) => path.basename(entry));
  return (
    names.some((name) => TESTNG_JAR.test(name)) &&
    names.some((name) => PLATFORM_ENGINE_JAR.test(name)) &&
    !names.some((name) => TESTNG_ENGINE_JAR.test(name))
  );
}

function hasNonArchunitCase(report: string, isArchunit: IsArchunit): boolean {
  const root = parseXml(readFileSync(report, 'utf8'));
  const suites = root.name === 'testsuites' ? childrenNamed(root, 'testsuite') : [root];
  return suites.some((suite) =>
    childrenNamed(suite, 'testcase').some(
      (testCase) =>
        !isArchunit(testCase.attrs['classname'] ?? suite.attrs['name'] ?? suiteNameOf(report)),
    ),
  );
}

export function requireTestngRun({ module, since, isArchunit, testRuntime }: TestngCheck): void {
  const tests = pitTests(module.testOutputDirectory, isArchunit);
  const byGradle = module.testReportFolders !== undefined;
  if (byGradle || !platformHidesTestng(testRuntime) || tests.length === 0) {
    return;
  }
  const reports = testReportDirectories(module).flatMap(([, directory]) =>
    freshReports(directory, since),
  );
  if (!reports.some((report) => hasNonArchunitCase(report, isArchunit))) {
    throw new Error(
      `Surefire ran none of the tests in ${module.basedir} but the ArchUnit classes: the JUnit Platform on its ` +
        'test classpath makes Surefire use its JUnit Platform provider, which runs TestNG tests only through ' +
        'the TestNG engine. Add org.junit.support:testng-engine to the test dependencies, or run TestNG in ' +
        'a Surefire execution of its own',
    );
  }
}
