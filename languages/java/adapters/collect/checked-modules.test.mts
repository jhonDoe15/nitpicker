import { describe, expect, it } from 'vitest';
import { scratchTrees } from '../../../../shared/test-support/scratch-trees.mts';
import path from 'node:path';
import { checkedModules, isWholeBuild, missesModules } from './checked-modules.mts';

const reports = scratchTrees('nitpicker-checked-modules-');

const MODULES = JSON.stringify([
  { key: 'module-app', path: ':app', dir: 'app' },
  { key: 'module-lib', path: ':lib', dir: 'lib' },
]);
const stopped = new Error('Gradle did not finish');

function place(reportBase: string) {
  return { reportBase, preset: 'java', projectRoot: reportBase };
}

describe('the Gradle projects whose checks finished', () => {
  it('are every project of a build that was not stopped', () => {
    const base = reports({ 'modules.json': MODULES, 'module-app/manifest.json': '{}' });

    expect(() => checkedModules({ tasks: [], error: undefined }, place(base))).toThrow(
      'The java preset found no Gradle reports for project :lib (lib): its nitpickerJava task did not run',
    );
  });

  it('are the projects with reports when the build was stopped at its deadline', () => {
    const base = reports({ 'modules.json': MODULES, 'module-app/manifest.json': '{}' });

    const report = checkedModules(
      { tasks: [], error: stopped, stoppedAfterMinutes: 20 },
      place(base),
    );

    expect([report.modules.map((module) => module.path), report.skipped]).toEqual([
      [':app'],
      [{ path: ':lib', dir: 'lib' }],
    ]);
  });

  it('keep the report error of a build whose tool task failed without being stopped', () => {
    const failed = {
      tasks: [{ project: ':lib', task: 'nitpickerPmd', reason: 'r' }],
      error: stopped,
    };

    expect(() => checkedModules(failed, place(reports({ 'modules.json': '{' })))).toThrow(
      SyntaxError,
    );
  });

  it('are none, with the preset named, when no project finished and no error was kept', () => {
    const noted = { tasks: [], error: undefined, stoppedAfterMinutes: 20 };

    expect(() => checkedModules(noted, place(reports({})))).toThrow(
      new Error('The java preset failed in every Gradle project'),
    );
  });

  it('are none, with the timeout as the failure, when no project finished or was listed', () => {
    const noted = { tasks: [], error: stopped, stoppedAfterMinutes: 20 };

    expect(() => checkedModules(noted, place(reports({ 'modules.json': MODULES })))).toThrow(
      stopped,
    );
    expect(() => checkedModules(noted, place(reports({})))).toThrow(stopped);
  });
});

describe('a Gradle run that holds the whole build', () => {
  const finished = { tasks: [], error: undefined };
  const rootModule = { key: 'root', path: ':', dir: '', reportRoot: '', manifest: {} };
  const one = { modules: [rootModule], manifest: {}, skipped: [] };

  it('is one root project with no settings that include another project or build', () => {
    expect(
      isWholeBuild(one, finished, reports({ 'settings.gradle': "rootProject.name = 'a'" })),
    ).toBe(true);
    expect(isWholeBuild(one, finished, reports({ 'build.gradle': '' }))).toBe(true);
  });

  it('misses no module in a whole multi-project build', () => {
    const lib = { ...rootModule, key: 'module-lib', path: ':lib', dir: 'lib' };
    const parent = reports({ 'settings.gradle': "include 'app'", 'app/build.gradle': '' });
    const many = { ...one, modules: [rootModule, lib] };

    expect(missesModules(many, finished, parent)).toBe(false);
    expect(missesModules(one, finished, path.join(parent, 'app'))).toBe(true);
    expect(
      missesModules({ ...one, skipped: [{ path: ':lib', dir: 'lib' }] }, finished, parent),
    ).toBe(true);
    expect(missesModules(one, { ...finished, stoppedAfterMinutes: 20 }, parent)).toBe(true);
  });

  it('is not a multi-project, composite, nested, failed or stopped run', () => {
    const lib = { ...rootModule, key: 'module-lib', path: ':lib', dir: 'lib' };
    const parent = reports({ 'settings.gradle': "include 'app'", 'app/build.gradle': '' });

    expect(isWholeBuild({ ...one, modules: [rootModule, lib] }, finished, reports({}))).toBe(false);
    expect(isWholeBuild(one, finished, reports({ 'settings.gradle': "includeBuild '../x'" }))).toBe(
      false,
    );
    expect(isWholeBuild(one, finished, path.join(parent, 'app'))).toBe(false);
    expect(isWholeBuild({ ...one, skipped: [{ path: ':lib', dir: 'lib' }] }, finished, '/x')).toBe(
      false,
    );
    expect(isWholeBuild(one, { ...finished, stoppedAfterMinutes: 20 }, reports({}))).toBe(false);
    expect(
      isWholeBuild(
        one,
        { tasks: [{ project: ':', task: 't', reason: 'r' }], error: stopped },
        '/x',
      ),
    ).toBe(false);
  });
});
