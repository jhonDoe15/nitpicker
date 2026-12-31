import { existsSync } from 'node:fs';
import path from 'node:path';
import { expect, it } from 'vitest';
import { useTempProjects } from '../../../../shared/test-support/temp-projects.mts';
import { moduleOf } from '../../builds/gradle-answer/read-answer.mts';
import { answeredModuleFields } from '../../builds/gradle-answer/test-support/gradle-files.mts';
import { answeredModules } from '../answered/answered-modules.mts';
import { readTestRuns, runCoverageTools } from './maven-test-phase.mts';

const projectWith = useTempProjects('nitpicker-test-phase-');
const passing = '<testcase name="t" classname="demo.ATest"/>';
const failing =
  '<testcase name="t" classname="demo.ATest"><failure message="no">no</failure></testcase>';

function answered(root: string) {
  const results = path.join(root, 'results');
  const tests = { results: [results], tasks: [{ name: 'test', results }], archunit: [] };
  const fields = answeredModuleFields(root, { name: 'app', sets: [{ name: 'main' }], tests });
  const [app] = answeredModules({ projectRoot: root, modules: [moduleOf(fields)], others: [] }, {});
  if (app === undefined) {
    throw new Error('no module');
  }
  return app.module;
}

it.each([
  [passing, true],
  [failing, false],
])('copies the results of a Gradle module only when its tests passed', (testCase, copied) => {
  const root = projectWith({
    'results/TEST-demo.ATest.xml': `<testsuite name="demo.ATest">${testCase}</testsuite>`,
  });
  const reportDir = path.join(root, 'report');

  readTestRuns({
    module: answered(root),
    reportDir,
    since: 0,
    isArchunit: () => false,
    projectRoot: root,
    testRuntime: [],
    retriesPass: false,
    quick: false,
    testsSkipped: false,
  });

  expect(existsSync(path.join(reportDir, 'test-results/test/TEST-demo.ATest.xml'))).toBe(copied);
});

it.each([
  ['the module', false, 'pit'],
  ['each test task', true, 'pit/mutations.xml'],
])('mutates %s', (_what, byTask, written) => {
  const root = projectWith({ 'report/x': '' });
  const reportDir = path.join(root, 'report');
  const module = answered(root);

  runCoverageTools({
    module: byTask ? module : { ...module, answered: undefined },
    reportDir,
    since: 0,
    testsRan: false,
    projectRoot: root,
    mutationScope: undefined,
    mutationOff: false,
    pitDeadline: undefined,
    tools: {},
    classpaths: { testRuntime: [] },
    configs: undefined,
    isArchunit: () => false,
  });

  expect(existsSync(path.join(reportDir, written))).toBe(true);
});
