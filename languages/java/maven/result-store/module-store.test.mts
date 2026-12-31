import { existsSync, mkdirSync, readFileSync, rmSync, utimesSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../../shared/test-support/temp-projects.mts';
import { findEngine } from '../../../../shared/engine/engine-binary.mts';
import { mavenModule } from '../test-support/maven-module.mts';
import type { ToolTask } from '../parallel/concurrent-tools.mts';
import { reuseStored, type StoredModule } from './module-store.mts';
import { pruneEntries } from './stored-results.mts';

const projectWith = useTempProjects('nitpicker-module-store-');
const INPUTS = {
  'a/src/main/java/A.java': 'class A {}',
  'a/src/test/java/ATest.java': 'class ATest {}',
  'a/src/main/resources/a.properties': 'a=1',
  'a/target/classes/A.class': 'a',
  'a/target/test-classes/ATest.class': 't',
  'a/pom.xml': '<project/>',
  'a/lombok.config': '',
  'lombok.config': '',
  'a/target/generated-sources/G.java': 'class G {}',
  'libs/main.jar': 'main',
  'libs/main-runtime.jar': 'main-runtime',
  'libs/test.jar': 'test',
  'libs/runtime.jar': 'runtime',
  'libs/tool.jar': 'tool',
  'config/checkstyle/checkstyle.xml': '<module/>',
  'roles.json': '{}',
};

function storedModule(root: string, extra: Readonly<Record<string, string>> = {}): StoredModule {
  const at = (file: string): string => path.join(root, file);
  return {
    projectRoot: root,
    reportDir: at('a/target/nitpicker'),
    environment: {
      NITPICKER_JAVA_RESULT_STORE: 'on',
      NITPICKER_CACHE_DIR: at('cache'),
      ...extra,
    },
    springRoles: at('roles.json'),
    module: mavenModule({
      basedir: at('a'),
      sourceRoots: [at('a/src/main/java')],
      testSourceRoots: [at('a/src/test/java')],
      resourceRoots: [at('a/src/main/resources')],
    }),
    classpaths: {
      mainCompile: [at('libs/main.jar')],
      mainRuntime: [at('libs/main-runtime.jar')],
      testCompile: [at('libs/test.jar')],
      testRuntime: [at('libs/runtime.jar')],
      dependencies: [],
    },
  };
}

type Run = { readonly ran: boolean; readonly report: string };

function checked(
  root: string,
  stored: StoredModule,
  output = 'out.txt',
  option = 'a',
  content = 'result',
): Run {
  const report = path.join(stored.reportDir, output);
  rmSync(stored.reportDir, { recursive: true, force: true });
  const task: ToolTask = {
    name: 'runFormat',
    url: import.meta.url,
    options: { reportDir: stored.reportDir, option, tool: path.join(root, 'libs/tool.jar') },
    run: () => undefined,
  };
  const reused = reuseStored([{ tasks: [task], stored }]);
  const pending = reused.tasks[0];
  if (pending !== undefined) {
    const folder = String(pending.options['reportDir']);
    mkdirSync(path.dirname(path.join(folder, output)), { recursive: true });
    writeFileSync(path.join(folder, output), content);
  }
  reused.keep();
  return { ran: pending !== undefined, report: readFileSync(report, 'utf8') };
}

describe.skipIf(findEngine({}) === undefined)('stored Java check results', () => {
  it('writes the stored report back instead of running the check again', () => {
    const root = projectWith(INPUTS);
    const stored = storedModule(root);
    expect(checked(root, stored)).toEqual({ ran: true, report: 'result' });
    expect(checked(root, stored)).toEqual({ ran: false, report: 'result' });
  });

  it.each(Object.keys(INPUTS))('runs again after %s changes', (input) => {
    const root = projectWith(INPUTS);
    const stored = storedModule(root);
    checked(root, stored);
    writeFileSync(path.join(root, input), 'changed');
    expect(checked(root, stored).ran).toBe(true);
  });

  it('runs again when an option or a nitpicker switch changes', () => {
    const root = projectWith(INPUTS);
    checked(root, storedModule(root));
    expect(checked(root, storedModule(root), 'out.txt', 'b').ran).toBe(true);
    expect(checked(root, storedModule(root, { NITPICKER_PMD_ENGINE: 'off' })).ran).toBe(true);
  });

  it('keys the policy file by its content, not by its temporary path', () => {
    const root = projectWith({ ...INPUTS, 'one/policy.json': '{}', 'two/policy.json': '{}' });
    const policy = (folder: string): StoredModule =>
      storedModule(root, {
        NITPICKER_POLICY: path.join(root, folder, 'policy.json'),
        NITPICKER_SHARED_BUILD_DIRECTORY: path.join(root, folder),
      });
    checked(root, policy('one'));
    expect(checked(root, policy('two')).ran).toBe(false);
    writeFileSync(path.join(root, 'two/policy.json'), '[]');
    expect(checked(root, policy('two')).ran).toBe(true);
  });

  it('runs no stored result for a module whose lombok.config imports another', () => {
    const root = projectWith({ ...INPUTS, 'a/lombok.config': 'import ../other.config\n' });
    const stored = storedModule(root);
    checked(root, stored);
    expect(checked(root, stored).ran).toBe(true);
  });

  it('keeps the files of a folder inside the report folder', () => {
    const root = projectWith(INPUTS);
    const stored = storedModule(root);
    checked(root, stored, 'errorprone/main.args');
    expect(checked(root, stored, 'errorprone/main.args')).toEqual({ ran: false, report: 'result' });
  });

  it('runs every check when asked to verify, and fails on a different result', () => {
    const root = projectWith(INPUTS);
    checked(root, storedModule(root));
    const verify = storedModule(root, { NITPICKER_JAVA_RESULT_STORE: 'verify' });
    expect(checked(root, verify).ran).toBe(true);
    expect(() => checked(root, verify, 'out.txt', 'a', 'other')).toThrow(
      /differ from a fresh run/u,
    );
  });

  it('stores a result whose engine log only says the engine answered', () => {
    const root = projectWith(INPUTS);
    const stored = storedModule(root);
    const said = 'the engine wrote these reports';
    checked(root, stored, 'structure-engine-log.txt', 'a', said);
    expect(checked(root, stored, 'structure-engine-log.txt', 'a', said).ran).toBe(false);
  });

  it.each([
    ['structure-engine-log.txt', 'not measured: out of memory'],
    ['pmd-engine-log.txt', 'a rule crashed'],
    ['custom-rules-run.json', '{"rules":[],"failure":"out of memory"}'],
    ['javac-lint-failed.txt', 'result'],
    ['errorprone-skipped.txt', 'result'],
  ])('never stores a result with %s', (output, content) => {
    const root = projectWith(INPUTS);
    const stored = storedModule(root);
    checked(root, stored, output, 'a', content);
    expect(checked(root, stored, output, 'a', content).ran).toBe(true);
  });

  it('keeps every check when the store is off', () => {
    const root = projectWith(INPUTS);
    const stored = storedModule(root, { NITPICKER_JAVA_RESULT_STORE: 'off' });
    checked(root, stored);
    expect(checked(root, stored).ran).toBe(true);
    expect(existsSync(path.join(root, 'cache'))).toBe(false);
  });

  it('removes entries that were not read for 14 days', () => {
    const root = projectWith({ 'old.json': '{}', 'new.json': '{}' });
    const day = 24 * 60 * 60 * 1000;
    const now = 100 * day;
    const old = new Date(now - 15 * day);
    const recent = new Date(now - day);
    utimesSync(path.join(root, 'old.json'), old, old);
    utimesSync(path.join(root, 'new.json'), recent, recent);
    pruneEntries(root, now);
    expect([
      existsSync(path.join(root, 'old.json')),
      existsSync(path.join(root, 'new.json')),
    ]).toEqual([false, true]);
  });
});
