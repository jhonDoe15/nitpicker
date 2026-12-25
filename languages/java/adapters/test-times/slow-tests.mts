import { existsSync, readdirSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { readOptional } from '../../../../shared/filesystem.mts';
import { childrenNamed, parseXml } from '../../../../shared/ingest/report-records.mts';
import { fieldOf, listOf, parseJson, textOf, textsOf } from '../../../../shared/values/readers.mts';
import { inheritedMethod } from './inherited-tests.mts';
import type { Locate } from './typed/locate-type.mts';
import { type Baseline, isChanged } from './sources/changed-tests.mts';
import { testClassLocator, type LocateClass } from './sources/test-class-sources.mts';
import { testMethod } from './test-methods.mts';
import type { JavaFinding } from '../typed/java-values.mts';
import { DECLARES_KOTEST_SPEC } from '../test-runtime/test-markers.mts';
import { MESSAGES, RULE_IDS, messageFields, renderMessage } from '../../../../shared/policy.mts';
import { SLOW_TEST_FIXES } from '../../../../shared/rules/slow-tests/slow-test-fixes.mts';
import { inModule } from '../../builds/paths/module-path.mts';
import { isIntegrationTest, isSpringBootTest, isUnitTestTask } from './integration-tests.mts';
import {
  shownSeconds,
  slowTestBudget,
  slowestRuns,
} from '../../../../shared/rules/slow-tests/slow-test-finding.mts';
import { sourceLocator } from '../source-locator/source-locator.mts';
import type { SlowOptions, SlowTest, TestCase } from './typed/slow-test-views.mts';

const SLOW_TEST_TOOL = 'test-runtime';
export const TEST_RESULTS_DIRECTORY = 'test-results';
const CONTAINERS_FILE = 'nitpicker-containers.json';
const MOVE_ADVICE = {
  gradle:
    ', or if it is an integration test, name it *IT or move it to an integration test source set',
  maven: ', or if it is an integration test, name it *IT so that Failsafe runs it',
};
const MAVEN_TASKS = new Set(['surefire', 'failsafe']);

const NOT_TIMED_OUTCOMES = ['failure', 'error', 'flakyFailure', 'flakyError', 'skipped'];

export function testCasesOf(xml: string, task: string): TestCase[] {
  const root = parseXml(xml);
  const suites = root.name === 'testsuites' ? childrenNamed(root, 'testsuite') : [root];
  return suites.flatMap((suite) =>
    childrenNamed(suite, 'testcase')
      .filter((testCase) =>
        NOT_TIMED_OUTCOMES.every((name) => childrenNamed(testCase, name).length === 0),
      )
      .map((testCase) => ({
        task,
        file: testCase.attrs['file'],
        className: testCase.attrs['classname'] ?? suite.attrs['name'] ?? '',
        name: testCase.attrs['name'] ?? '',
        seconds: Number((testCase.attrs['time'] ?? '0').replaceAll(',', '')),
      })),
  );
}

function readContainers(directory: string): Map<string, string[]> {
  const file = path.join(directory, CONTAINERS_FILE);
  const entries = existsSync(file) ? listOf(parseJson(readFileSync(file, 'utf8'))) : [];
  return new Map(
    entries.map((entry): [string, string[]] => [
      JSON.stringify([textOf(fieldOf(entry, 'className')), textOf(fieldOf(entry, 'name'))]),
      textsOf(fieldOf(entry, 'containers')),
    ]),
  );
}

function readTestCases(reportRoot: string): TestCase[] {
  const resultsRoot = path.join(reportRoot, TEST_RESULTS_DIRECTORY);
  const tasks = existsSync(resultsRoot) ? readdirSync(resultsRoot).sort() : [];
  return tasks.flatMap((task) => {
    const directory = path.join(resultsRoot, task);
    const containers = readContainers(directory);
    return readdirSync(directory)
      .filter((name) => name.endsWith('.xml'))
      .sort()
      .flatMap((name) => testCasesOf(readFileSync(path.join(directory, name), 'utf8'), task))
      .map((testCase) => {
        const found = containers.get(JSON.stringify([testCase.className, testCase.name]));
        return found === undefined ? testCase : { ...testCase, containers: found };
      });
  });
}

function withContainerPath(
  testCase: TestCase,
  locateClass: LocateClass,
  projectRoot: string,
): TestCase {
  const { containers, ...plain } = testCase;
  if (containers === undefined) {
    return testCase;
  }
  const text = readOptional(projectRoot, locateClass(testCase.className));
  return text !== undefined && DECLARES_KOTEST_SPEC.test(text)
    ? { ...plain, name: [...containers, testCase.name].join('/') }
    : plain;
}

function isIntegration(
  testCase: TestCase,
  text: string | undefined,
  context: { locate: Locate; projectRoot: string },
): boolean {
  return (
    isIntegrationTest({
      className: testCase.className,
      unitSource: isUnitTestTask(testCase.task),
    }) ||
    (text !== undefined && isSpringBootTest(text, context))
  );
}

function slowFix(task: string, integration: boolean): string {
  const move = integration ? '' : MOVE_ADVICE[MAVEN_TASKS.has(task) ? 'maven' : 'gradle'];
  return renderMessage(SLOW_TEST_FIXES.java, { move });
}

function slowTestFinding({
  testCase,
  method,
  limit,
  integration,
  modulePath,
  ...slow
}: SlowTest): JavaFinding {
  const source = slow.declaring?.source ?? slow.source;
  const file = source ?? '.';
  const exception = JSON.stringify({
    rule: RULE_IDS.slowTest,
    paths: [inModule(modulePath, file)],
    reason: '...',
  });
  return {
    tool: SLOW_TEST_TOOL,
    rule: RULE_IDS.slowTest,
    path: file,
    identity: `test:${testCase.className}#${testCase.name}`,
    ...(method === undefined ? {} : { location: { line: method.line } }),
    ...messageFields(MESSAGES.slowTest, {
      name: `${String(testCase.className.split('.').at(-1)).replaceAll('$', '.')} ${testCase.name}`,
      seconds: shownSeconds(testCase.seconds, limit),
      kind: integration ? 'an integration' : 'a unit',
      limit,
      fix: slowFix(testCase.task, integration),
      exception,
    }),
    classification: 'enforceable',
  };
}

function baselineOf({ baseline, testRoots, modulePath }: SlowOptions): Baseline | undefined {
  const root = baseline?.baselineRoot;
  const roots = testRoots.map((testRoot) => inModule(modulePath, testRoot));
  return root === undefined ? undefined : { root, locateClass: testClassLocator(root, roots) };
}

export function readSlowTestFindings(options: SlowOptions): JavaFinding[] {
  const { reportRoot, projectRoot, testRoots, limits, baseline, modulePath } = options;
  if (baseline?.snapshot === 'base') {
    return [];
  }
  const budget = slowTestBudget(limits);
  const locate = sourceLocator(projectRoot, testRoots);
  const locateClass = testClassLocator(projectRoot, testRoots);
  const base = baselineOf(options);
  return slowestRuns(
    readTestCases(reportRoot).map((testCase) =>
      withContainerPath(testCase, locateClass, projectRoot),
    ),
    (testCase) => `${testCase.className}#${testCase.name}`,
  ).flatMap((testCase) => {
    const source = locateClass(testCase.className);
    const text = readOptional(projectRoot, source);
    const integration = isIntegration(testCase, text, { locate, projectRoot });
    const limit = integration ? budget.integrationTestSeconds : budget.unitTestSeconds;
    const own =
      text === undefined ? undefined : testMethod(text, testCase.name, testCase.className);
    const declaring =
      own === undefined && text !== undefined
        ? inheritedMethod({ text, testCase, locate, projectRoot })
        : undefined;
    const method = own ?? declaring?.method;
    const slow: SlowTest = {
      testCase,
      source,
      text,
      method,
      declaring,
      limit,
      integration,
      modulePath,
      testRoots,
      projectRoot,
    };
    const counted = testCase.seconds > limit && (base === undefined || isChanged(slow, base));
    return counted ? [slowTestFinding(slow)] : [];
  });
}
