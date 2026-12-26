import { mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { defined } from '../../builds/test-support/defined.mts';
import { runMavenPreset } from '../maven-build.mts';
import { readReactor } from '../maven-project.mts';
import { holdsWholeReactor, isInside, mavenScope, missesUsers } from './maven-scope.mts';

const roots: string[] = [];

afterEach(() => {
  for (const root of roots.splice(0)) {
    rmSync(root, { recursive: true, force: true });
  }
});

const MODULES = {
  '.': { packaging: 'pom', modules: ['core', 'app', 'web', 'tools'] },
  core: {},
  app: { depends: ['core'] },
  web: { depends: ['app'] },
  tools: {},
};

type Spec = { packaging?: string; modules?: string[]; depends?: string[] };

function project(
  name: string,
  { packaging = 'jar', modules = [], depends = [] }: Spec,
  root: string,
  directory: string,
) {
  const basedir = path.join(root, directory);
  const listed = modules.map((module) => `<module>${module}</module>`).join('');
  const dependencies = depends
    .map((id) => `<dependency><groupId>demo</groupId><artifactId>${id}</artifactId></dependency>`)
    .join('');
  return `<project><groupId>demo</groupId><artifactId>${name}</artifactId><packaging>${packaging}</packaging>
<modules>${listed}</modules><dependencies>${dependencies}</dependencies>
<build><directory>${basedir}/target</directory><sourceDirectory>${basedir}/src/main/java</sourceDirectory>
<testSourceDirectory>${basedir}/src/test/java</testSourceDirectory></build></project>`;
}

function reactorOn(disk: Readonly<Record<string, Spec>>) {
  const root = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-maven-reactor-')));
  roots.push(root);
  mkdirSync(path.join(root, '.git'));
  const effective: string[] = [];
  for (const [directory, spec] of Object.entries(disk)) {
    const name = directory === '.' ? 'demo' : directory;
    mkdirSync(path.join(root, directory), { recursive: true });
    const pom = project(name, spec, root, directory);
    writeFileSync(path.join(root, directory, 'pom.xml'), pom);
    effective.push(pom);
  }
  return { root, effective: `<projects>${effective.join('')}</projects>` };
}

function scopeOf(changedFiles: string[] | undefined, projectDirectory = '.') {
  const { root, effective } = reactorOn(MODULES);
  const projectRoot = path.join(root, projectDirectory);
  const modules = readReactor(root, effective);
  return mavenScope({ modules, projectRoot, mavenRoot: root, changedFiles });
}

describe('the modules a Maven run reports', () => {
  it('are all of them, with no selection, when nothing narrows the run', () => {
    const scope = scopeOf(undefined);

    expect(scope.reported).toHaveLength(5);
    expect(scope.selection).toEqual([]);
    expect(scope.notAffected).toEqual([]);
  });

  it('are the changed module and its dependents, built with the modules they need', () => {
    const scope = scopeOf(['app/src/main/java/demo/App.java']);

    expect(scope.selection).toEqual(['-pl', 'app,web', '-am']);
    expect(scope.notAffected).toEqual(['core', 'tools']);
  });

  it('are every dependent of a shared module', () => {
    const scope = scopeOf(['core/pom.xml']);

    expect(scope.selection).toEqual(['-pl', 'core,app,web', '-am']);
    expect(scope.notAffected).toEqual(['tools']);
  });

  it('are all of them when a file of the root changed', () => {
    const scope = scopeOf(['pom.xml']);

    expect(scope.selection).toEqual([]);
    expect(scope.notAffected).toEqual([]);
  });

  it('are only the module of the project folder, run from the reactor with -pl and -am', () => {
    const scope = scopeOf(undefined, 'app');

    expect(scope.reported.map((module) => path.basename(module.basedir))).toEqual(['app']);
    expect(scope.selection).toEqual(['-pl', 'app', '-am']);
    expect(scope.notAffected).toEqual([]);
  });
});

describe('the Maven build of a project folder that is a module of a reactor', () => {
  function buildCall(projectDirectory: string, policy: Readonly<Record<string, unknown>>) {
    const { root, effective } = reactorOn(MODULES);
    const calls: { args: readonly string[]; cwd: string | undefined }[] = [];
    const spawn = (
      _command: string,
      args: readonly string[],
      options: { readonly cwd?: string | undefined },
    ) => {
      const output = args.find((argument: string) => argument.startsWith('-Doutput='));
      if (output !== undefined) {
        writeFileSync(output.slice('-Doutput='.length), effective);
        return { status: 0, stdout: '', stderr: '' };
      }
      calls.push({ args, cwd: options.cwd });
      return { status: 1, stdout: '', stderr: '[ERROR] stop after the build goals' };
    };

    expect(() =>
      runMavenPreset(path.join(root, projectDirectory), { maven: 'mvn', spawn, policy }),
    ).toThrow('stop after the build goals');
    return { call: defined(calls[0]), root };
  }

  it('runs Maven from the top aggregator for the module and the modules it needs', () => {
    const { call, root } = buildCall('app', {});

    expect(call.cwd).toBe(root);
    expect(call.args.slice(call.args.indexOf('-pl'), call.args.indexOf('-pl') + 3)).toEqual([
      '-pl',
      'app',
      '-am',
    ]);
  });

  it('builds only the affected modules of a whole-reactor project', () => {
    const { call, root } = buildCall('.', { changedFiles: ['web/src/main/java/demo/Web.java'] });

    expect(call.cwd).toBe(root);
    expect(call.args[call.args.indexOf('-pl') + 1]).toBe('web');
  });

  it('keeps the whole reactor when the change cannot be placed in a module', () => {
    const { call } = buildCall('.', { changedFiles: ['README.md'] });

    expect(call.args).not.toContain('-pl');
  });
});

describe('isInside', () => {
  it('treats a folder whose name starts with two dots as inside, and a sibling as outside', () => {
    const root = reactorOn({ '.': {}, '..odd': {}, other: {} }).root;

    expect(isInside(root, path.join(root, '..odd'))).toBe(true);
    expect(isInside(path.join(root, 'other'), path.join(root, '..odd'))).toBe(false);
    expect(isInside(root, root)).toBe(true);
  });
});

describe('a run that holds the whole reactor', () => {
  function wholeOf(projectDirectory: string, changedFiles?: string[], failed?: string) {
    const { root, effective } = reactorOn(MODULES);
    const projectRoot = path.join(root, projectDirectory);
    const reactor = readReactor(root, effective);
    const scope = mavenScope({ modules: reactor, projectRoot, mavenRoot: root, changedFiles });
    const checked = scope.reported.filter(
      (module) => !module.basedir.endsWith(`/${String(failed)}`),
    );
    return holdsWholeReactor({ reactor, checked });
  }

  it('is a run from the reactor root that checks every module', () => {
    expect(wholeOf('.')).toBe(true);
  });

  it('is not a run of one module folder, of the affected modules, or with a failed module', () => {
    expect(wholeOf('app')).toBe(false);
    expect(wholeOf('.', ['web/src/main/java/demo/Web.java'])).toBe(false);
    expect(wholeOf('.', undefined, 'tools')).toBe(false);
  });

  it('may miss users of a class only from one module folder or after a failure', () => {
    const { root, effective } = reactorOn(MODULES);
    const reactor = readReactor(root, effective);
    const unseen = (folder: string, failed: number) =>
      missesUsers({ reactor, failed, projectRoot: path.join(root, folder) });

    expect([unseen('.', 0), unseen('app', 0), unseen('.', 1)]).toEqual([false, true, true]);
  });

  it('is a single-module project', () => {
    const { root, effective } = reactorOn({ '.': {} });
    const reactor = readReactor(root, effective);

    expect(holdsWholeReactor({ reactor, checked: reactor })).toBe(true);
  });
});

describe('the modules a change reaches', () => {
  const moduleOf = (name: string, packaging: string, requires: readonly string[] = []) => ({
    coordinates: `demo:${name}`,
    packaging,
    basedir: path.resolve('/nitpicker-absent-reactor', name),
    requires,
  });
  const scope = (changedFiles: string[]) =>
    mavenScope({
      modules: [moduleOf('.', 'pom'), moduleOf('app', 'jar', ['org.slf4j:slf4j-api'])],
      projectRoot: path.resolve('/nitpicker-absent-reactor'),
      mavenRoot: path.resolve('/nitpicker-absent-reactor'),
      changedFiles,
    });

  it('ignore a dependency from outside the reactor', () => {
    expect(
      scope(['app/src/main/java/A.java']).reported.map((module) => module.coordinates),
    ).toEqual(['demo:app']);
  });

  it('are all of them when the change reaches no module with code', () => {
    expect(scope([]).reported.map((module) => module.coordinates)).toEqual(['demo:.', 'demo:app']);
    expect(scope([]).notAffected).toEqual([]);
  });
});

describe('a build the Maven preset refuses', () => {
  const effectiveOnly = (effective: string) => (_command: string, args: readonly string[]) => {
    const output = args.find((argument) => argument.startsWith('-Doutput='));
    writeFileSync(String(output).slice('-Doutput='.length), effective);
    return { status: 0, stdout: '', stderr: '' };
  };

  it('is one where every module has packaging pom', () => {
    const { root, effective } = reactorOn({ '.': { packaging: 'pom' } });

    expect(() => runMavenPreset(root, { maven: 'mvn', spawn: effectiveOnly(effective) })).toThrow(
      `No Maven module under ${root} builds Java classes: every module has packaging pom`,
    );
  });

  it('is one of a preset that needs Gradle', () => {
    const { root } = reactorOn({ '.': {} });

    expect(() => runMavenPreset(root, { maven: 'mvn', policy: { preset: 'android' } })).toThrow(
      'The android preset needs a Gradle build, and this project builds with Maven',
    );
  });
});

describe('a reactor whose effective POM names no artifact of a module file', () => {
  it('matches the module by its build directory and skips an empty module entry', () => {
    const root = path.resolve('/nitpicker-absent-reactor');
    const effective =
      '<project><groupId>demo</groupId><artifactId>app</artifactId><modules><module/></modules>' +
      `<build><directory>${root}/target</directory></build></project>`;

    expect(readReactor(root, effective).map((module) => module.coordinates)).toEqual(['demo:app']);
  });

  it.each([
    ['before', [0, 1]],
    ['after', [1, 0]],
  ])('takes the project built nearest the module, listed %s a nested one', (_, order) => {
    const root = path.resolve('/nitpicker-absent-reactor');
    const projects = [
      ['app', `${root}/target`],
      ['nested', `${root}/nested/target`],
    ].map(
      ([name, build]) =>
        `<project><groupId>demo</groupId><artifactId>${String(name)}</artifactId>` +
        `<build><directory>${String(build)}</directory></build></project>`,
    );
    const effective = `<projects>${order.map((index) => projects[index]).join('')}</projects>`;

    expect(readReactor(root, effective).map((module) => module.coordinates)).toEqual(['demo:app']);
  });
});
