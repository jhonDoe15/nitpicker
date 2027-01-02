import { mavenModule } from '../../../maven/test-support/maven-module.mts';
import { javaPolicyOf } from '../../../adapters/typed/java-values.mts';
import { existsSync, mkdirSync, mkdtempSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { JavaFinding, JavaPolicy } from '../../../adapters/typed/java-values.mts';
import { readOptions } from '../../../adapters/options/java-read-options.mts';
import { moduleReviewRoots } from '../../../maven/manifest/maven-manifest.mts';
import { MAVEN_REPORT_DIRECTORY, type MavenModule } from '../../../maven/typed/maven-values.mts';
import {
  createReuseProjects,
  JAVA_ROOT,
} from '../../../adapters/reuse/test-support/reuse-projects.mts';
import { mavenReportProjects } from '../../java-modules.mts';
import { reviewRuleFindings } from '../../typed/source-rules.mts';
import { reportModuleProjects } from '../../project-wide.mts';
import {
  computeReusePart,
  reviewRulesAhead,
  stopReuseAhead,
  takeReuseAhead,
} from '../reuse-ahead.mts';
import { claimPlannedReview } from './planned-runs.mts';
import { pollsWhile, STAMPS_FILE, started, type Started } from '../reuse-files.mts';
import { REUSE_PART, reuseRequest, reviewRequest, sourceStamps } from '../reuse-request.mts';
import { pause } from '../../../../../shared/engine/module/session/session-launch.mts';
import { planGradleReview, startGradleReuse, startMavenReuse } from '../reuse-start.mts';

const { project } = createReuseProjects();

const TEST_ROOT = 'src/test/java';
const WALKER = `package shop;

class Walker {
  int total(Node node) {
    if (node == null) { return 0; }
    return node.value + total(node.next);
  }
}
`;
const ROOTS = {
  sourceRoots: [JAVA_ROOT],
  kotlinSourceRoots: [],
  testSourceRoots: [TEST_ROOT],
  resourceRoots: [],
};
const POLICY: JavaPolicy = { exclude: ['**/Walker7.java'] };

type Inputs = Parameters<typeof reviewRuleFindings>[1];

function walkers(prefix = ''): Record<string, string> {
  return Object.fromEntries(
    Array.from({ length: 50 }, (_, index) => [
      path.join(prefix, `${JAVA_ROOT}/shop/Walker${String(index)}.java`),
      WALKER.replace('class Walker', `class Walker${String(index)}`),
    ]),
  );
}

function largeProject(): string {
  const root = project({ ...walkers(), 'src/main/resources/.keep': '' });
  mkdirSync(path.join(root, TEST_ROOT), { recursive: true });
  return root;
}

function reuseRunsFrom(added: { mock: { calls: readonly (readonly [string, Started])[] } }) {
  return added.mock.calls.map(([, run]) => run).filter((run) => run.part === REUSE_PART);
}

function inProcess(calls: Inputs[]) {
  return (root: string, options: Inputs): JavaFinding[] => {
    calls.push(options);
    return reviewRuleFindings(root, options);
  };
}

function gradleReport(reportBase: string, roots = ROOTS) {
  const manifest = { ...roots, versions: {}, spring: false };
  return {
    modules: [
      { key: 'root', path: ':', dir: '', reportRoot: path.join(reportBase, 'root'), manifest },
    ],
  };
}

function reviewInputs(report: ReturnType<typeof gradleReport>): Inputs {
  return {
    projects: reportModuleProjects(report.modules, 'root'),
    kotlin: false,
    policy: readOptions(POLICY),
  };
}

function writePlan(planFile: string, roots: Readonly<Record<string, unknown>> = ROOTS): void {
  writeFileSync(planFile, JSON.stringify([{ key: 'root', path: ':', dir: '', manifest: roots }]));
}

afterEach(() => {
  stopReuseAhead();
  vi.restoreAllMocks();
});

describe('the review rules started before Gradle from its module plan', () => {
  it('keeps the planned run when the plan reads as the report, with the in-process findings', () => {
    const root = largeProject();
    const reportBase = mkdtempSync(path.join(tmpdir(), 'nitpicker-report-'));
    const planned = planGradleReview(root, reportBase, POLICY);
    writePlan(planned?.planFile ?? '');
    const report = gradleReport(reportBase);
    const calls: Inputs[] = [];

    startGradleReuse(root, report, { policy: POLICY, planned: planned?.key });

    expect(existsSync(path.dirname(planned?.planFile ?? ''))).toBe(true);
    const findings = reviewRulesAhead(root, reviewInputs(report), inProcess(calls));
    expect(calls).toEqual([]);
    expect(findings).toEqual(reviewRuleFindings(root, reviewInputs(report)));
    expect(findings).toHaveLength(49);
  });

  it('keeps a planned run of a Node process when the structure engine is off', () => {
    vi.stubEnv('NITPICKER_STRUCTURE_ENGINE', 'off');
    const root = largeProject();
    const reportBase = mkdtempSync(path.join(tmpdir(), 'nitpicker-report-'));
    const planned = planGradleReview(root, reportBase, POLICY);
    writePlan(planned?.planFile ?? '');
    const report = gradleReport(reportBase);
    const calls: Inputs[] = [];

    startGradleReuse(root, report, { policy: POLICY, planned: planned?.key });

    const findings = reviewRulesAhead(root, reviewInputs(report), inProcess(calls));
    expect(calls).toEqual([]);
    expect(findings).toEqual(reviewRuleFindings(root, reviewInputs(report)));
    vi.unstubAllEnvs();
  });

  it('stops the planned run when the report lists other roots, and still reads the findings', () => {
    const root = largeProject();
    const reportBase = mkdtempSync(path.join(tmpdir(), 'nitpicker-report-'));
    const planned = planGradleReview(root, reportBase, POLICY);
    writePlan(planned?.planFile ?? '', { ...ROOTS, sourceRoots: [] });
    const report = gradleReport(reportBase);
    const calls: Inputs[] = [];

    startGradleReuse(root, report, { policy: POLICY, planned: planned?.key });

    expect(existsSync(path.dirname(planned?.planFile ?? ''))).toBe(false);
    expect(reviewRulesAhead(root, reviewInputs(report), inProcess(calls))).toHaveLength(49);
    expect(calls).toEqual([]);
  });

  it('stops the planned run at once when Gradle wrote no plan', () => {
    const root = largeProject();
    const reportBase = mkdtempSync(path.join(tmpdir(), 'nitpicker-report-'));
    const planned = planGradleReview(root, reportBase, POLICY);

    startGradleReuse(root, gradleReport(reportBase), { policy: POLICY, planned: planned?.key });

    expect(existsSync(path.dirname(planned?.planFile ?? ''))).toBe(false);
  });

  it('stops the planned run when the plan lists no module', () => {
    const root = largeProject();
    const reportBase = mkdtempSync(path.join(tmpdir(), 'nitpicker-report-'));
    const planned = planGradleReview(root, reportBase, POLICY);
    writeFileSync(planned?.planFile ?? '', '[]');
    const report = gradleReport(reportBase);
    const calls: Inputs[] = [];

    startGradleReuse(root, report, { policy: POLICY, planned: planned?.key });

    expect(existsSync(path.dirname(planned?.planFile ?? ''))).toBe(false);
    expect(reviewRulesAhead(root, reviewInputs(report), inProcess(calls))).toHaveLength(49);
    expect(calls).toEqual([]);
  });

  it('keeps the reuse search planned before Gradle when the plan reads as the report', () => {
    const root = largeProject();
    const reportBase = mkdtempSync(path.join(tmpdir(), 'nitpicker-report-'));
    const added = vi.spyOn(started, 'add');
    const planned = planGradleReview(root, reportBase, POLICY);
    writePlan(planned?.planFile ?? '', { ...ROOTS, published: false });
    const report = gradleReport(reportBase);

    startGradleReuse(root, report, { policy: POLICY, planned: planned?.key });

    expect(new Set(reuseRunsFrom(added).map(({ folder }) => folder)).size).toBe(1);
    const request = reuseRequest(root, reviewInputs(report));
    expect(takeReuseAhead(request)).toEqual(computeReusePart(request));
  });

  it('searches again when the build added sources after the planned search read them', () => {
    const root = largeProject();
    const reportBase = mkdtempSync(path.join(tmpdir(), 'nitpicker-report-'));
    const added = vi.spyOn(started, 'add');
    const planned = planGradleReview(root, reportBase, POLICY);
    const ahead = reuseRunsFrom(added)[0]?.folder ?? '';
    writePlan(planned?.planFile ?? '', { ...ROOTS, published: false });
    const stamps = path.join(ahead, STAMPS_FILE);
    for (const milliseconds of pollsWhile(() => !existsSync(stamps), 50)) {
      pause(milliseconds);
    }
    writeFileSync(path.join(root, JAVA_ROOT, 'shop/Added.java'), 'package shop;\nclass Added {}\n');

    startGradleReuse(root, gradleReport(reportBase), { policy: POLICY, planned: planned?.key });

    expect(existsSync(ahead)).toBe(false);
    expect(new Set(reuseRunsFrom(added).map(({ folder }) => folder)).size).toBe(2);
  });

  it('claims nothing under a key no run was started with', () => {
    const added = vi.spyOn(started, 'add');
    claimPlannedReview('planned:never-started', 'request');

    expect(added).not.toHaveBeenCalled();
    added.mockRestore();
  });

  it('is not planned for a project with too few sources', () => {
    const root = project({ [`${JAVA_ROOT}/shop/Walker.java`]: WALKER });

    expect(planGradleReview(root, root, POLICY)).toBeUndefined();
  });

  it('stamps the Spring config files, so a result computed during the build sees their changes', () => {
    const root = largeProject();
    writeFileSync(path.join(root, 'src/main/resources/application.yml'), 'a: 1\n', {
      flag: 'w',
    });
    const request = reviewRequest(root, { ...reviewInputs(gradleReport(root)), policy: {} });

    expect(Object.keys(sourceStamps(request ?? '')).toSorted()).toEqual(
      [
        ...Object.keys(walkers()),
        'src/main/resources/.keep',
        'src/main/resources/application.yml',
      ].toSorted(),
    );
  });

  it('is not planned when the review inputs cannot go to a process', () => {
    const root = largeProject();

    expect(planGradleReview(root, root, javaPolicyOf({ exclude: new Set(['x']) }))).toBeUndefined();
  });
});

describe('the review rules started when Maven lists the modules', () => {
  function module(root: string, name: string): MavenModule {
    const basedir = path.join(root, name);
    return mavenModule({
      coordinates: `shop:${name || 'root'}:1`,
      basedir,
      sourceRoots: [path.join(basedir, JAVA_ROOT)],
      testSourceRoots: [path.join(basedir, TEST_ROOT)],
      resourceRoots: [path.join(basedir, 'src/main/resources')],
      published: name === 'shop-a',
    });
  }

  function kotlinModule(root: string): MavenModule {
    const entry = module(root, '');
    return {
      ...entry,
      kotlin: {
        sourceRoots: [path.join(entry.basedir, 'src/main/kotlin')],
        testSourceRoots: [path.join(entry.basedir, 'src/test/kotlin')],
        jdkToolchain: undefined,
        allOpen: { annotations: [], presets: [] },
      },
    };
  }

  function writeManifest(entry: MavenModule): void {
    const directory = path.join(entry.basedir, MAVEN_REPORT_DIRECTORY);
    mkdirSync(directory, { recursive: true });
    const manifest = { ...moduleReviewRoots(entry), build: 'maven', published: entry.published };
    writeFileSync(path.join(directory, 'manifest.json'), JSON.stringify(manifest));
  }

  it.each([
    ['a reactor of two modules', ['shop-a', 'shop-b'], 98],
    ['a single module at the root', [''], 49],
  ])('computes the request the written manifests give, in %s', (_, names, count) => {
    const root = project(
      Object.fromEntries(names.flatMap((name) => Object.entries(walkers(name)))),
    );
    const modules = names.map((name) => module(root, name));

    startMavenReuse(root, modules, POLICY);
    for (const entry of modules) {
      writeManifest(entry);
    }

    const moduleDirs = modules.map(({ basedir }) => basedir);
    const calls: unknown[] = [];
    const inputs = {
      projects: mavenReportProjects(root, moduleDirs, MAVEN_REPORT_DIRECTORY),
      kotlin: false,
      policy: readOptions(POLICY),
    };
    const findings = reviewRulesAhead(root, inputs, (_root, options) => {
      calls.push(options);
      return [];
    });
    expect(findings).toHaveLength(count);
    expect(calls).toEqual([]);
  });

  it('keeps the kotlin roots of a Kotlin project in the request the written manifests give', () => {
    const root = project(walkers());
    const entry = kotlinModule(root);
    const kotlinPolicy: JavaPolicy = { ...POLICY, preset: 'kotlin' };

    startMavenReuse(root, [entry], kotlinPolicy);
    writeManifest(entry);

    const calls: unknown[] = [];
    const inputs = {
      projects: mavenReportProjects(root, [entry.basedir], MAVEN_REPORT_DIRECTORY),
      kotlin: true,
      policy: readOptions(kotlinPolicy),
    };
    const findings = reviewRulesAhead(root, inputs, (_root, options) => {
      calls.push(options);
      return [];
    });
    expect(findings).toHaveLength(49);
    expect(calls).toEqual([]);
  });
});
