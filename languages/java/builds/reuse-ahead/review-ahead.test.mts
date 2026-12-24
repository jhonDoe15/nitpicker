import { ChildProcess } from 'node:child_process';
import { once } from 'node:events';
import { existsSync, mkdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { afterEach, describe, expect, it, onTestFinished, vi } from 'vitest';
import type { JavaFinding, JavaPolicy } from '../../adapters/typed/java-values.mts';
import { withEngineNoticesSync } from '../../../../shared/engine/notices/notice-scope.mts';
import { reviewRuleFindings } from '../project-wide.mts';
import { computeAheadPart } from './reuse-ahead-compute.mts';
import {
  computeReusePart,
  launchReuseProcess,
  reviewPart,
  reviewRulesAhead,
  startReuseAhead,
  stopReuseAhead,
} from './reuse-ahead.mts';
import { REQUEST_FILE, RESULT_FILE, SILENCE_LIMIT_MS, STATUS_FILE } from './reuse-files.mts';
import {
  REVIEW_PART,
  requestOf,
  reuseRequest,
  reviewRequest,
  sourceStamps,
} from './reuse-request.mts';
import { startGradleReuse, startMavenReview } from './reuse-start.mts';
import { mavenReportProjects } from '../java-modules.mts';
import { MAVEN_REPORT_DIRECTORY } from '../../maven/typed/maven-values.mts';
import { readOptions } from '../../adapters/options/java-read-options.mts';
import {
  createReuseProjects,
  JAVA_ROOT,
} from '../../adapters/reuse/test-support/reuse-projects.mts';

const { project } = createReuseProjects();

const TEST_ROOT = 'src/test/java';
const WALKER_FILE = `${JAVA_ROOT}/shop/Walker.java`;
const WALKER = `package shop;

class Walker {
  int total(Node node) {
    if (node == null) { return 0; }
    return node.value + total(node.next);
  }
}
`;
const PROJECTS = [
  {
    reportRoot: '',
    qualifier: '',
    sourceRoots: [JAVA_ROOT],
    kotlinSourceRoots: [],
    testSourceRoots: [TEST_ROOT],
    kotlinTestSourceRoots: [],
    kotlinExcludedFiles: [],
    resourceRoots: [],
  },
];

type Inputs = {
  readonly projects: readonly unknown[];
  readonly kotlin: boolean;
  readonly policy: JavaPolicy;
};

function walkerProject(): string {
  return project({
    [WALKER_FILE]: WALKER,
    [`${TEST_ROOT}/shop/WalkerTest.java`]: 'package shop;\nclass WalkerTest {}\n',
  });
}

function inputsWith(policy: JavaPolicy = {}): Inputs {
  return { projects: PROJECTS, kotlin: false, policy };
}

/** `reviewRuleFindings` that records each in-process call. */
function inProcess(calls: Inputs[]) {
  return (root: string, options: Inputs): JavaFinding[] => {
    calls.push(options);
    return reviewRuleFindings(root, { ...options, projects: PROJECTS });
  };
}

function rules(findings: readonly JavaFinding[]): string[] {
  return findings.map(({ rule }) => rule).toSorted();
}

/** A child that already exited, leaving `result` and a passed status behind in its folder. */
function finishedWith(result: (folder: string) => unknown) {
  return (folder: string): ChildProcess => {
    writeFileSync(path.join(folder, RESULT_FILE), JSON.stringify(result(folder)));
    writeFileSync(path.join(folder, STATUS_FILE), JSON.stringify({ passed: true }));
    return Object.assign(new ChildProcess(), { exitCode: 0 });
  };
}

afterEach(() => {
  vi.useRealTimers();
  stopReuseAhead();
});

describe('the review rules computed ahead in a child process', () => {
  it('takes the child result for the same inputs, equal to the in-process findings', () => {
    const root = walkerProject();
    const request = reviewRequest(root, inputsWith());
    startReuseAhead(request ?? '');
    const calls: Inputs[] = [];

    const ahead = reviewRulesAhead(root, inputsWith(), inProcess(calls));

    expect(calls).toEqual([]);
    expect(ahead).toEqual(reviewRuleFindings(root, { ...inputsWith(), projects: PROJECTS }));
    expect(rules(ahead)).toEqual(['SelfRecursion']);
  });

  it('computes in-process, never an empty list, when the child fails', () => {
    const root = walkerProject();
    startReuseAhead(reviewRequest(root, inputsWith()) ?? '', (folder) => {
      writeFileSync(path.join(folder, REQUEST_FILE), '{');
      return launchReuseProcess(folder);
    });
    const calls: Inputs[] = [];

    expect(rules(reviewRulesAhead(root, inputsWith(), inProcess(calls)))).toEqual([
      'SelfRecursion',
    ]);
    expect(calls).toHaveLength(1);
  });

  it('computes in-process when the child result has no findings list', () => {
    const root = walkerProject();
    const request = reviewRequest(root, inputsWith()) ?? '';
    startReuseAhead(
      request,
      finishedWith(() => ({
        stamps: sourceStamps(request),
        part: {},
        notices: [{ step: 'java-repeats', failed: true }, { step: 'stated-values' }],
      })),
    );
    const calls: Inputs[] = [];
    const run = withEngineNoticesSync(() => reviewRulesAhead(root, inputsWith(), inProcess(calls)));

    expect(rules(run.value)).toEqual(['SelfRecursion']);
    expect(run.runNotes).toEqual([]);
    expect(run.failures).toEqual([]);
    expect(calls).toHaveLength(1);
  });

  it('computes in-process when the child went silent past its limit', () => {
    const root = walkerProject();
    vi.useFakeTimers({ toFake: ['Date'] });
    startReuseAhead(reviewRequest(root, inputsWith()) ?? '', () =>
      Object.assign(new ChildProcess(), { exitCode: null }),
    );
    vi.setSystemTime(Date.now() + SILENCE_LIMIT_MS + 1);
    const calls: Inputs[] = [];

    expect(rules(reviewRulesAhead(root, inputsWith(), inProcess(calls)))).toEqual([
      'SelfRecursion',
    ]);
    expect(calls).toHaveLength(1);
  });

  it('drops a child result once a test source changed after the child read it', () => {
    const root = walkerProject();
    const request = reviewRequest(root, inputsWith()) ?? '';
    startReuseAhead(
      request,
      finishedWith(() => ({ stamps: sourceStamps(request), part: { findings: [] } })),
    );
    writeFileSync(path.join(root, TEST_ROOT, 'shop/WalkerTest.java'), 'class Changed {}\n');
    const calls: Inputs[] = [];

    reviewRulesAhead(root, inputsWith(), inProcess(calls));

    expect(calls).toHaveLength(1);
  });

  it('keeps the reuse run going when it takes the review run', () => {
    const root = walkerProject();
    const reuse = reuseRequest(root, inputsWith());
    const folders: string[] = [];
    startReuseAhead(reuse, (folder) => {
      folders.push(folder);
      return Object.assign(new ChildProcess(), { exitCode: null });
    });
    startReuseAhead(
      reviewRequest(root, inputsWith()) ?? '',
      finishedWith(() => ({})),
    );

    reviewRulesAhead(root, inputsWith(), inProcess([]));

    expect(existsSync(folders[0] ?? '')).toBe(true);
  });
});

describe('stopping an ahead run', () => {
  it('signals no process for a child that has no pid, whose signal would reach the whole group', () => {
    const child = Object.assign(new ChildProcess(), { exitCode: null });
    const kill = vi.spyOn(child, 'kill').mockReturnValue(false);
    startReuseAhead(reviewRequest(walkerProject(), inputsWith()) ?? '', () => child);

    stopReuseAhead();

    expect(kill).not.toHaveBeenCalled();
  });

  it('ends only the child while it is still starting', async () => {
    const parent = vi.fn();
    process.on('SIGTERM', parent);
    onTestFinished(() => {
      process.off('SIGTERM', parent);
    });
    const children: ChildProcess[] = [];
    startReuseAhead(reviewRequest(walkerProject(), inputsWith()) ?? '', (folder) => {
      const child = launchReuseProcess(folder);
      children.push(child);
      return child;
    });
    const ended = children.map((child) => once(child, 'exit'));

    stopReuseAhead();

    expect(await Promise.all(ended)).toEqual([[null, 'SIGTERM']]);
    expect(parent).not.toHaveBeenCalled();
  });
});

describe('policy options that do not survive JSON', () => {
  it.each([
    ['a Set', { exclude: new Set(['x']) }],
    ['a Map', { neverReturns: new Map([['a', 'b']]) }],
    ['a function', { exclude: [() => 'x'] }],
    ['a missing array entry', { exclude: [undefined] }],
    ['a number JSON cannot hold', { neverReturns: [Number.NaN] }],
    ['a class instance', { exclude: [new Date(0)] }],
  ])('keep %s in-process, as given', (_name, policy) => {
    const root = walkerProject();
    const calls: Inputs[] = [];
    const given = { ...inputsWith(), policy };

    expect(reviewRequest(root, given)).toBeUndefined();
    reviewRulesAhead(root, given, (_root, options) => {
      calls.push(options);
      return [];
    });
    expect(calls.map(({ policy: used }) => used)).toEqual([policy]);
  });

  it('carry plain values and leave out the options the review rules do not read', () => {
    const root = walkerProject();
    const policy = { exclude: ['gen/**'], neverReturns: ['shop.Exit.now'], layout: () => 'x' };
    const bare = { depth: 2, parent: null };
    Reflect.setPrototypeOf(bare, null);
    const projects = [{ ...PROJECTS[0], bare }];

    expect(JSON.parse(reviewRequest(root, { projects, kotlin: true, policy }) ?? '{}')).toEqual({
      part: REVIEW_PART,
      projectRoot: root,
      kotlin: true,
      projects: [{ ...PROJECTS[0], bare: { depth: 2, parent: null } }],
      policy: { exclude: ['gen/**'], neverReturns: ['shop.Exit.now'] },
    });
  });
});

describe('starting the review child from a Gradle report', () => {
  it('starts it beside the reuse child for a large project', () => {
    const files = Object.fromEntries(
      Array.from({ length: 50 }, (_, index) => [
        `${JAVA_ROOT}/shop/Walker${String(index)}.java`,
        WALKER.replace('class Walker', `class Walker${String(index)}`),
      ]),
    );
    const root = project(files);
    mkdirSync(path.join(root, TEST_ROOT), { recursive: true });
    const report = {
      modules: [{ key: 'root', dir: '', reportRoot: '', manifest: { sourceRoots: [JAVA_ROOT] } }],
    };
    const projects = [{ ...PROJECTS[0], testSourceRoots: [] }];
    const calls: Inputs[] = [];

    startGradleReuse(root, report);

    const findings = reviewRulesAhead(
      root,
      { projects, kotlin: false, policy: { neverReturns: [] } },
      inProcess(calls),
    );
    expect(calls).toEqual([]);
    expect(findings).toHaveLength(50);
  });

  it('leaves the review to the process that asks for it when its policy cannot go to a child process', () => {
    const files = Object.fromEntries(
      Array.from({ length: 50 }, (_, index) => [
        `${JAVA_ROOT}/shop/Walker${String(index)}.java`,
        WALKER.replace('class Walker', `class Walker${String(index)}`),
      ]),
    );
    const root = project(files);
    mkdirSync(path.join(root, TEST_ROOT), { recursive: true });
    const report = {
      modules: [{ key: 'root', dir: '', reportRoot: '', manifest: { sourceRoots: [JAVA_ROOT] } }],
    };
    const projects = [{ ...PROJECTS[0], testSourceRoots: [] }];
    const calls: Inputs[] = [];

    startGradleReuse(root, report, { policy: { exclude: [undefined] } });

    const findings = reviewRulesAhead(
      root,
      { projects, kotlin: false, policy: { neverReturns: [] } },
      inProcess(calls),
    );
    expect(calls).toHaveLength(1);
    expect(findings).toHaveLength(50);
  });
});

describe('the part an ahead run computes', () => {
  it('is the review findings for a review request and the reuse facts for any other', () => {
    const root = walkerProject();
    const review = reviewRequest(root, inputsWith()) ?? '';
    const reuse = reuseRequest(root, { ...inputsWith(), projects: PROJECTS });

    expect(computeAheadPart(review)).toEqual(
      reviewPart(reviewRuleFindings(root, { ...inputsWith(), projects: PROJECTS })),
    );
    expect(computeAheadPart(reuse)).toEqual(computeReusePart(reuse));
  });
});

describe('starting the review child from the Maven module reports', () => {
  function mavenProject(modules: readonly string[]): string {
    const files = Object.fromEntries(
      Array.from({ length: 50 }, (_, index) => [
        path.join(
          modules[index % modules.length] ?? '',
          `${JAVA_ROOT}/shop/Walker${String(index)}.java`,
        ),
        WALKER.replace('class Walker', `class Walker${String(index)}`),
      ]),
    );
    const manifests = Object.fromEntries(
      modules.map((module) => [
        path.join(module, MAVEN_REPORT_DIRECTORY, 'manifest.json'),
        JSON.stringify({
          sourceRoots: [JAVA_ROOT],
          testSourceRoots: [TEST_ROOT],
          published: false,
        }),
      ]),
    );
    return project({ ...files, ...manifests });
  }

  it.each([
    ['a reactor of two modules', ['shop-a', 'shop-b']],
    ['a single module at the root', ['']],
  ])('takes the child result for the projects the report reads, in %s', (_, modules) => {
    const root = mavenProject(modules);
    const moduleDirs = modules.map((module) => path.join(root, module));
    const calls: Inputs[] = [];
    const policy = { exclude: ['**/Walker7.java'], completeBuild: true };

    startMavenReview(root, moduleDirs, policy);

    const findings = reviewRulesAhead(
      root,
      {
        projects: mavenReportProjects(root, moduleDirs, MAVEN_REPORT_DIRECTORY),
        kotlin: false,
        policy: { ...readOptions(policy), reportDirectory: MAVEN_REPORT_DIRECTORY },
      },
      inProcess(calls),
    );
    expect(calls).toEqual([]);
    expect(findings).toHaveLength(49);
  });

  it('starts nothing when the module reports cannot be read', () => {
    const root = project({ [`${JAVA_ROOT}/shop/A.java`]: 'package shop;\nclass A {}\n' });
    const calls: Inputs[] = [];

    startMavenReview(root, [path.join(root, 'missing')]);

    expect(reviewRulesAhead(root, inputsWith(), inProcess(calls))).toEqual([]);
    expect(calls).toEqual([inputsWith()]);
  });
});

describe('requestOf', () => {
  it('reads a project that gives no qualifier as the root project', () => {
    const request = JSON.stringify({ projects: [{ published: true }] });

    expect(requestOf(request).projects).toEqual([
      {
        qualifier: '',
        sourceRoots: [],
        kotlinSourceRoots: [],
        kotlinExcludedFiles: [],
        published: true,
      },
    ]);
  });
});
