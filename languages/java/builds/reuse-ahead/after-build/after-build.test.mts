import { mkdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { readKotlinDuplicateFindings } from '../../../adapters/kotlin/kotlin-duplicates.mts';
import {
  createReuseProjects,
  JAVA_ROOT,
} from '../../../adapters/reuse/test-support/reuse-projects.mts';
import { fieldOf } from '../../../../../shared/values/readers.mts';
import { errorProneFindings } from '../../../adapters/errorprone/java-errorprone.mts';
import { findingsOf } from '../../../adapters/typed/java-values.mts';
import { computeAheadPart } from '../reuse-ahead-compute.mts';
import { stopReuseAhead } from '../reuse-ahead.mts';
import { started, STATUS_FILE } from '../reuse-files.mts';
import { partOf } from '../reuse-request.mts';
import { afterBuildRun, startAfterBuild } from './after-build.mts';

const addRun = vi.spyOn(started, 'add');

const { project } = createReuseProjects();
const KOTLIN_ROOT = 'src/main/kotlin';
const RESOURCES = 'src/main/resources';
const OPTIONS = { resourceRoots: [RESOURCES], sourceRoots: [JAVA_ROOT] };

afterEach(() => {
  stopReuseAhead();
  addRun.mockClear();
});

function springProject(): string {
  return project({
    [`${RESOURCES}/application.properties`]: 'spring.datasource.url=jdbc:postgresql://db/shop\n',
    [`${JAVA_ROOT}/shop/Shop.java`]: 'package shop;\n\nclass Shop {\n}\n',
  });
}

function asWritten(findings: unknown): unknown {
  return JSON.parse(JSON.stringify(findings));
}

function rulesIn(findings: unknown): string[] {
  return findingsOf(findings).map(({ tool, rule }) => `${tool}/${rule}`);
}

function partsAside(): string[] {
  return addRun.mock.calls.map(([request]) => partOf(request));
}

describe('a part of the report computed after the build', () => {
  it('gives in a process of its own what it gives in this one', () => {
    const inputs = { projectRoot: springProject(), options: OPTIONS };
    const here = startAfterBuild('spring', inputs)();
    expect(partsAside()).toEqual([]);

    const aside = startAfterBuild('spring', inputs, { aside: true })();

    expect(partsAside()).toEqual(['spring']);
    expect(aside).toEqual(asWritten(here));
    expect(rulesIn(aside)).toEqual(['spring/datasource-without-timeout']);
  });

  it('reads every module Error Prone report as the report process does', () => {
    const projectRoot = springProject();
    const reportRoot = path.join(projectRoot, 'build/nitpicker');
    const written = [
      {
        file: path.join(projectRoot, JAVA_ROOT, 'shop/Shop.java'),
        line: 3,
        column: 1,
        kind: 'WARNING',
        message: '[DeadException] Exception created but not thrown',
      },
    ];
    mkdirSync(reportRoot, { recursive: true });
    writeFileSync(path.join(reportRoot, 'errorprone.json'), JSON.stringify(written));
    const modules = [
      { key: 'root', path: '', reportRoot, dir: '', manifest: { sourceRoots: [JAVA_ROOT] } },
    ];
    const inputs = { projectRoot, modules, javaStyle: '' };

    const aside = startAfterBuild('error-prone', inputs, { aside: true })();

    expect(partsAside()).toEqual(['error-prone']);
    expect(aside).toEqual(asWritten(startAfterBuild('error-prone', inputs)()));
    expect(findingsOf(fieldOf(aside, reportRoot)).map(({ rule }) => rule)).toEqual([
      'DeadException',
    ]);
    const context = { reportRoot, roots: [projectRoot], lintedRoots: [JAVA_ROOT] };
    expect(errorProneFindings({ [reportRoot]: [] }, context)).toEqual([]);
    expect(errorProneFindings({}, context)).toHaveLength(1);
  });

  it('is computed from its written request the way it is computed here', () => {
    const inputs = { projectRoot: springProject(), options: OPTIONS };
    const here = startAfterBuild('spring', inputs)();

    const answer = computeAheadPart(JSON.stringify({ part: 'spring', inputs }));

    expect(answer).toEqual({ value: here });
    expect(rulesIn(here)).toEqual(['spring/datasource-without-timeout']);
  });

  it('is computed here once when its process failed', () => {
    const inputs = { projectRoot: springProject(), options: OPTIONS };
    const join = startAfterBuild('spring', inputs, { aside: true });
    const folder = String(addRun.mock.lastCall?.[1].folder);
    writeFileSync(path.join(folder, STATUS_FILE), JSON.stringify({ passed: false }));

    expect(rulesIn(join())).toEqual(['spring/datasource-without-timeout']);
    expect(join()).toBe(join());
  });

  it('computes a design part in its own process', () => {
    const projectRoot = springProject();
    const reportBase = path.join(projectRoot, 'build/nitpicker');
    const inputs = { projectRoot, policy: undefined, modules: [], reportBase };

    startAfterBuild('gradle-design', inputs, { aside: true });

    expect(partsAside()).toEqual(['gradle-design']);
  });

  it('stays here when an input cannot be written down', () => {
    const inputs = { projectRoot: springProject(), options: { ...OPTIONS, extra: () => 1 } };

    startAfterBuild('spring', inputs, { aside: true });

    expect(partsAside()).toEqual([]);
  });

  it('looks for duplicates in the Kotlin sources of the Kotlin preset', () => {
    const lines = Array.from(
      { length: 12 },
      (_, at) => `  println(first${String(at)} + ${String(at)})`,
    );
    const copy = (name: string) => `package shop\n\nfun ${name}() {\n${lines.join('\n')}\n}\n`;
    const projectRoot = project({
      [`${KOTLIN_ROOT}/shop/One.kt`]: copy('one'),
      [`${KOTLIN_ROOT}/shop/Two.kt`]: copy('two'),
    });
    const reportRoot = path.join(projectRoot, 'build/nitpicker');
    const manifest = { sourceRoots: [], kotlinSourceRoots: [KOTLIN_ROOT] };
    const clones = (preset: string) => {
      startAfterBuild('duplicates', { projectRoot, policy: { preset }, reportRoot, manifest })();
      return findingsOf(readKotlinDuplicateFindings(reportRoot, projectRoot));
    };

    expect(clones('java')).toEqual([]);
    expect(clones('kotlin').map(({ rule }) => rule)).toContain('duplicate-clone');
  });

  it('gets a process of its own only in a project with many sources', () => {
    const many = Object.fromEntries(
      Array.from({ length: 50 }, (_, at) => [`${JAVA_ROOT}/shop/A${String(at)}.java`, '']),
    );
    const projects = [{ sourceRoots: [JAVA_ROOT] }];

    expect(afterBuildRun(springProject(), {}, projects).aside).toBe(false);
    expect(afterBuildRun(project(many), {}, projects).aside).toBe(true);
  });
});
