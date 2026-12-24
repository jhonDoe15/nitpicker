import { mkdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { SHARED_BUILD_DIRECTORY_ENVIRONMENT } from '../../../../../../core/tooling/build-once/build-once.mts';
import type { EngineRun } from '../../../../../../shared/engine/engine-run.mts';
import { useTempProjects } from '../../../../../../shared/test-support/temp-projects.mts';
import { HEAD, loadChecking, queryRule } from '../../../test-support/pmd-engine-setup.mts';
import { sourcePattern } from '../../pmd-rulesets.mts';
import { loadCheckKey } from './load-check-key.mts';
import { loadFailure } from './pmd-load-check.mts';

const projectWith = useTempProjects('nitpicker-pmd-load-');
const TOOLS = { javaHome: '/jdk', pmdClasspath: ['/pmd-cli.jar', '/pmd-java.jar'] };

type Module = { readonly plan: typeof TOOLS & { reportDir: string }; readonly rulesets: string[] };

function moduleIn(root: string, name: string, rules = queryRule('Theirs')): Module {
  const folder = path.join(root, name);
  const reportDir = path.join(folder, 'build');
  mkdirSync(reportDir, { recursive: true });
  const project = path.join(reportDir, 'pmd-project.xml');
  const main = path.join(reportDir, 'pmd-main.xml');
  writeFileSync(project, `${HEAD}${rules}</ruleset>`);
  writeFileSync(
    main,
    `${HEAD}${sourcePattern('exclude', path.join(folder, 'src/test'))}` +
      `<rule ref="${project}"/><rule ref="${project}/Theirs"/><rule ref="category/java/design.xml"/></ruleset>`,
  );
  return { plan: { ...TOOLS, reportDir }, rulesets: [main, project] };
}

function keyOf({ plan, rulesets }: Module): string {
  return loadCheckKey(plan, rulesets);
}

describe('the PMD load check of a build', () => {
  beforeEach(() => {
    vi.stubEnv(SHARED_BUILD_DIRECTORY_ENVIRONMENT, projectWith({}));
  });
  afterEach(() => {
    vi.unstubAllEnvs();
  });

  it('asks PMD once for modules whose rulesets differ only in where they are', () => {
    const root = projectWith({});
    const { check, calls } = loadChecking({ status: 0, stderr: '' });

    const failures = ['app', 'core-api', 'web'].map((name) => {
      const { plan, rulesets } = moduleIn(root, name);
      return loadFailure(plan, rulesets, check);
    });

    expect(failures).toEqual([undefined, undefined, undefined]);
    expect(calls).toHaveLength(1);
  });

  it('asks PMD once about rulesets it rejects and stops every module that uses them', () => {
    const root = projectWith({});
    const { check, calls } = loadChecking({ status: 1, stderr: 'INFO a\n ERROR bad priority\n' });
    const modules = ['app', 'web'].map((name) => moduleIn(root, name));

    expect(modules.map(({ plan, rulesets }) => loadFailure(plan, rulesets, check))).toEqual(
      modules.map(({ rulesets }) => `PMD does not load ${rulesets.join(', ')}: ERROR bad priority`),
    );
    expect(calls).toHaveLength(1);
  });

  it('asks PMD again after a check that did not finish', () => {
    const { plan, rulesets } = moduleIn(projectWith({}), 'app');
    const runs: EngineRun[] = [
      { status: undefined, stdout: '', stderr: 'spawnSync java ETIMEDOUT' },
      { status: 0, stdout: '', stderr: '' },
    ];
    const check = () => runs.shift() ?? { status: 9, stdout: '', stderr: '' };

    expect(loadFailure(plan, rulesets, check)).toBe(
      `PMD does not load ${rulesets.join(', ')}: exit status undefined`,
    );
    expect(loadFailure(plan, rulesets, check)).toBeUndefined();
  });

  it('passes on what kept the check from starting', () => {
    const { plan, rulesets } = moduleIn(projectWith({}), 'app');
    const check = () => {
      throw new Error('no java');
    };

    expect(() => loadFailure(plan, rulesets, check)).toThrow('no java');
  });

  it('asks PMD for every module when the run has no shared folder', () => {
    vi.stubEnv(SHARED_BUILD_DIRECTORY_ENVIRONMENT, '');
    const { plan, rulesets } = moduleIn(projectWith({}), 'app');
    const { check, calls } = loadChecking({ status: 0, stderr: '' });

    loadFailure(plan, rulesets, check);
    loadFailure(plan, rulesets, check);

    expect(calls).toHaveLength(2);
  });
});

describe('loadCheckKey', () => {
  it('tells rulesets apart by the rules of the files they refer to', () => {
    const root = projectWith({});
    const [main = ''] = moduleIn(root, 'app').rulesets;
    const [other = ''] = moduleIn(root, 'web', queryRule('Theirs', { message: 'b' })).rulesets;

    expect(loadCheckKey(TOOLS, [main])).not.toBe(loadCheckKey(TOOLS, [other]));
  });

  it('ends on rulesets that refer to each other', () => {
    const root = projectWith({});
    const [first, second] = ['first.xml', 'second.xml'].map((name) => path.join(root, name));
    writeFileSync(String(first), `<ruleset><rule ref="${String(second)}/X"/></ruleset>`);
    writeFileSync(String(second), `<ruleset><rule ref="${String(first)}/X"/></ruleset>`);

    expect(loadCheckKey(TOOLS, [String(first)])).toMatch(/^pmd-load-[\da-f]{64}$/u);
  });

  it('tells the JDK, the PMD jars and the order of the rulesets apart', () => {
    const { plan, rulesets } = moduleIn(projectWith({}), 'app');
    const keys = [
      keyOf({ plan, rulesets }),
      keyOf({ plan: { ...plan, javaHome: '/other' }, rulesets }),
      keyOf({ plan: { ...plan, pmdClasspath: ['/pmd-cli.jar'] }, rulesets }),
      keyOf({ plan, rulesets: rulesets.toReversed() }),
    ];

    expect(new Set(keys).size).toBe(keys.length);
  });

  it.each([
    ['a quoted path', String.raw`\Q/a/src/\E.*`, String.raw`\Q/b/src/\E.*`, true],
    ['an escaped path', String.raw`/a\.b/src/.*`, '/b/src/.*', true],
    ['an expression that may be invalid', '/a/(src', '/b/(src', false],
    ['a class escape', String.raw`\p{Lu}`, String.raw`\p{Xx}`, false],
  ])('compares %s in a pattern: %s and %s', (_case, first, second, isShared) => {
    const root = projectWith({});
    const keys = [first, second].map((pattern, index) => {
      const file = path.join(root, `${String(index)}.xml`);
      writeFileSync(file, `${HEAD}<exclude-pattern>${pattern}</exclude-pattern></ruleset>`);
      return loadCheckKey(TOOLS, [file]);
    });

    expect(keys[0] === keys[1]).toBe(isShared);
  });
});
