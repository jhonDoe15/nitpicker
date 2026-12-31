import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { fieldOf, parseJson } from '../../../../shared/values/readers.mts';
import { temporaryTrees } from '../../test-support/temporary-trees.mts';
import { mavenModule } from '../test-support/maven-module.mts';
import { MAVEN_REPORT_DIRECTORY } from '../typed/maven-values.mts';
import { runToolsConcurrently } from '../parallel/concurrent-tools.mts';
import { analyzeModules } from './maven-module.mts';

vi.mock('../parallel/concurrent-tools.mts', () => ({ runToolsConcurrently: vi.fn() }));

const trees = temporaryTrees('nitpicker-module-queue-');

afterEach(() => {
  trees.cleanup();
  vi.mocked(runToolsConcurrently).mockClear();
});

type Requests = Parameters<typeof analyzeModules>[0];
const NO_CLASSES = {
  dependencies: [],
  mainCompile: [],
  mainRuntime: [],
  testCompile: [],
  testRuntime: [],
};
const FAILED_CASE = [
  '<testsuite name="demo.ATest" tests="1" failures="1">',
  '<testcase classname="demo.ATest" name="adds"><failure message="expected 2"/></testcase>',
  '</testsuite>',
].join('');

function requestsIn(root: string, request: Partial<Requests[number]>): Requests {
  return ['a', 'b'].map((name) => {
    const basedir = path.join(root, name);
    mkdirSync(path.join(basedir, MAVEN_REPORT_DIRECTORY), { recursive: true });
    return {
      projectRoot: root,
      module: mavenModule({ basedir, sourceRoots: [path.join(basedir, 'src/main/java')] }),
      classpaths: NO_CLASSES,
      tools: {},
      configs: {},
      pinned: {},
      environment: { NITPICKER_ENGINE: 'off' },
      style: {
        javaStyle: 'none',
        indentation: '2',
        formatterFlags: [],
        formatterVersion: undefined,
      },
      project: { projectRoot: root, baselineRoot: undefined, reactor: [] },
      kotlinOptions: undefined,
      spring: false,
      featureFolders: undefined,
      springRoles: undefined,
      springRules: undefined,
      since: 0,
      retriesPass: false,
      quick: true,
      testsSkipped: false,
      mutationOff: true,
      mutationScope: undefined,
      pitHistory: { snapshot: undefined, baselineRoot: undefined, projectRoot: undefined },
      pitDeadline: undefined,
      ...request,
    };
  });
}

function testsFailedIn(root: string): unknown[] {
  return ['a', 'b'].map((name) => {
    const manifest = path.join(root, name, MAVEN_REPORT_DIRECTORY, 'manifest.json');
    return fieldOf(parseJson(readFileSync(manifest, 'utf8')), 'testsFailed');
  });
}

describe('analyzeModules', () => {
  it.each([false, true])('writes the manifest of every module, tests skipped: %s', (skipped) => {
    const root = trees.tree();
    const requests = requestsIn(root, { testsSkipped: skipped });

    expect(analyzeModules(requests, { quick: true, spawn: undefined })).toEqual([]);
    expect(testsFailedIn(root)).toEqual(skipped ? [true, true] : [undefined, undefined]);
  });

  it.each([
    [2, true],
    [1, false],
  ])('tells Error Prone whether another of %d modules runs beside it: %s', (count, beside) => {
    analyzeModules(requestsIn(trees.tree(), {}).slice(0, count), { quick: true, spawn: undefined });

    const tasks = vi.mocked(runToolsConcurrently).mock.calls.flatMap(([queued]) => queued);
    const told = tasks
      .filter(({ name }) => name === 'runErrorProne')
      .map(({ options }) => options['besideModules']);
    expect(told).toEqual(Array.from({ length: count }, () => beside));
  });

  it('names the source roots of a module whose tests failed', () => {
    const root = trees.tree();
    const requests = requestsIn(root, { quick: false });
    const reports = path.join(root, 'b/target/surefire-reports');
    mkdirSync(reports, { recursive: true });
    writeFileSync(path.join(reports, 'TEST-demo.ATest.xml'), FAILED_CASE);

    const failures = analyzeModules(requests.slice(1), { quick: true, spawn: undefined });

    expect(failures.map(({ roots }) => roots)).toEqual([['src/main/java']]);
  });
});
