import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { readKotlinDuplicateFindings } from '../../../adapters/kotlin/kotlin-duplicates.mts';
import {
  createReuseProjects,
  JAVA_ROOT,
} from '../../../adapters/reuse/test-support/reuse-projects.mts';
import { callUntyped, findingsOf } from '../../../adapters/typed/java-values.mts';
import type * as ReuseAhead from '../reuse-ahead.mts';
import { computeAheadPart } from '../reuse-ahead-compute.mts';
import { afterBuildRun, startAfterBuild } from './after-build.mts';

const ahead = vi.hoisted(() => ({ takeAhead: vi.fn<(request: string) => unknown>() }));

vi.mock('../reuse-ahead.mts', async (importOriginal) => {
  const actual = await importOriginal<typeof ReuseAhead>();
  ahead.takeAhead.mockImplementation(actual.takeAhead);
  return { ...actual, takeAhead: ahead.takeAhead };
});

const { project } = createReuseProjects();
const { stopReuseAhead } = await import('../reuse-ahead.mts');
const KOTLIN_ROOT = 'src/main/kotlin';
const RESOURCES = 'src/main/resources';
const OPTIONS = { resourceRoots: [RESOURCES], sourceRoots: [JAVA_ROOT] };

afterEach(() => {
  stopReuseAhead();
  ahead.takeAhead.mockClear();
});

function springProject(): string {
  return project({
    [`${RESOURCES}/application.properties`]: 'spring.datasource.url=jdbc:postgresql://db/shop\n',
    [`${JAVA_ROOT}/shop/Shop.java`]: 'package shop;\n\nclass Shop {\n}\n',
  });
}

function rulesIn(findings: unknown): unknown {
  return JSON.parse(JSON.stringify(findings));
}

describe('a part of the report computed after the build', () => {
  it('gives in a process of its own what it gives in this one', () => {
    const inputs = { projectRoot: springProject(), options: OPTIONS };
    const here = startAfterBuild('spring', inputs)();
    expect(ahead.takeAhead).not.toHaveBeenCalled();

    const aside = startAfterBuild('spring', inputs, { aside: true })();

    expect(ahead.takeAhead).toHaveReturnedWith({ value: rulesIn(here) });
    expect(aside).toEqual(rulesIn(here));
    expect(aside).toMatchObject([{ tool: 'spring', rule: 'datasource-without-timeout' }]);
  });

  it('is computed from its written request the way it is computed here', () => {
    const inputs = { projectRoot: springProject(), options: OPTIONS };

    const answer = computeAheadPart(JSON.stringify({ part: 'spring', inputs }));

    expect(answer).toEqual({ value: startAfterBuild('spring', inputs)() });
    expect(answer).toMatchObject({ value: [{ rule: 'datasource-without-timeout' }] });
  });

  it('is computed here once when its process gave nothing', () => {
    ahead.takeAhead.mockReturnValueOnce(undefined);
    const inputs = { projectRoot: springProject(), options: OPTIONS };
    const join = startAfterBuild('spring', inputs, { aside: true });

    expect(join()).toMatchObject([{ tool: 'spring', rule: 'datasource-without-timeout' }]);
    expect(join()).toBe(join());
    expect(ahead.takeAhead).toHaveBeenCalledTimes(1);
  });

  it('stays here when an input cannot be written down', () => {
    const inputs = { projectRoot: springProject(), options: { ...OPTIONS, extra: () => 1 } };

    startAfterBuild('spring', inputs, { aside: true })();

    expect(ahead.takeAhead).not.toHaveBeenCalled();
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
      return findingsOf(callUntyped(readKotlinDuplicateFindings, reportRoot, projectRoot));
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
