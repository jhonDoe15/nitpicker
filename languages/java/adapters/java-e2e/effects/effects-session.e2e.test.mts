import { spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, readdirSync, readFileSync, rmSync } from 'node:fs';
import path from 'node:path';
import { beforeEach, describe, expect, it } from 'vitest';
import { findEngine } from '../../../../../shared/engine/engine-binary.mts';
import { openBuildSessions } from '../../../../../shared/engine/module/session/build-sessions.mts';
import { useTempProjects } from '../../../../../shared/test-support/temp-projects.mts';
import { fieldOf, listOf, parseJson, textOf } from '../../../../../shared/values/readers.mts';
import { finishGradleEffects } from '../../../builds/effects/gradle-effects.mts';
import { INIT_SCRIPT } from '../../../catalog/java-build.mts';
import { startMavenEffects } from '../../../maven/effects/maven-effects-engine.mts';

const enabled = process.env['NITPICKER_JAVA_E2E'] === '1';
const engineOn = findEngine(process.env) !== undefined;
const gradle = process.env['NITPICKER_GRADLE'] ?? 'gradle';
const MODULES = ['core', 'app', 'web'];
const NEEDS: Readonly<Record<string, readonly string[]>> = {
  core: [],
  app: ['core'],
  web: ['app', 'core'],
};
const LOOPS = [
  'Service.all|Store.read()>Statement.executeQuery()',
  'Page.render|Service.one()>Store.read()>Statement.executeQuery()',
];

const FILES = {
  'settings.gradle': "include 'core', 'app', 'web'\n",
  'core/build.gradle': "plugins { id 'java-library' }\n",
  'app/build.gradle': "plugins { id 'java-library' }\ndependencies { api project(':core') }\n",
  'web/build.gradle':
    "plugins { id 'java-library' }\ndependencies { implementation project(':app') }\n",
  'core/src/main/java/c/Store.java': `package c;
import java.sql.*;
public class Store {
  private Connection connection;
  public ResultSet read(int id) throws SQLException {
    return connection.createStatement().executeQuery("select " + id);
  }
}
`,
  'app/src/main/java/a/Service.java': `package a;
import c.Store;
import java.sql.SQLException;
public class Service {
  public void all(Store store, int[] ids) throws SQLException {
    for (int id : ids) { store.read(id); }
  }
  public void one(Store store) throws SQLException { store.read(1); }
}
`,
  'web/src/main/java/w/Page.java': `package w;
import a.Service;
import c.Store;
import java.sql.SQLException;
public class Page {
  public void render(Service service, java.util.List<Store> stores) throws SQLException {
    for (Store store : stores) { service.one(store); }
  }
}
`,
};

const projectWith = useTempProjects('nitpicker-effects-session-');

function compiled(project: string, argumentList: readonly string[]): void {
  const result = spawnSync(
    gradle,
    [
      '--console=plain',
      '--quiet',
      '--parallel',
      '-I',
      INIT_SCRIPT,
      `-Pnitpicker.node=${process.execPath}`,
      ...argumentList,
      'nitpickerEffects',
      '--rerun-tasks',
    ],
    { cwd: project, encoding: 'utf8', timeout: 180_000 },
  );
  expect({ status: result.status, stderr: result.status === 0 ? '' : result.stderr }).toEqual({
    status: 0,
    stderr: '',
  });
}

function reportRoots(project: string): string[] {
  return MODULES.map((module) => path.join(project, module, 'build', 'nitpicker'));
}

function reports(roots: readonly string[]): unknown[] {
  return roots.map((root) => parseJson(readFileSync(path.join(root, 'effects.json'), 'utf8')));
}

function details(found: readonly unknown[]): string[] {
  return found.flatMap((report) =>
    listOf(fieldOf(report, 'violations')).map((violation) => textOf(fieldOf(violation, 'detail'))),
  );
}

function sessionRequests(roots: readonly string[]): boolean[] {
  return roots.map((root) => {
    const request = parseJson(readFileSync(path.join(root, 'effects-engine.json'), 'utf8'));
    return typeof fieldOf(request, 'session') === 'string';
  });
}

function killSessions(directory: string): void {
  for (const folder of readdirSync(directory)) {
    const ready = path.join(directory, folder, 'session.json');
    if (existsSync(ready)) {
      process.kill(Number(fieldOf(parseJson(readFileSync(ready, 'utf8')), 'pid')), 'SIGKILL');
    }
  }
}

function gradleRun(project: string, mode: 'off' | 'on' | 'killed') {
  const sessions = mode === 'off' ? undefined : openBuildSessions();
  const roots = reportRoots(project);
  try {
    compiled(
      project,
      sessions === undefined ? [] : [`-Pnitpicker.engineSessions=${sessions.directory}`],
    );
    const sent = sessionRequests(roots);
    if (mode === 'killed') {
      killSessions(sessions?.directory ?? '');
      roots.forEach((root) => {
        rmSync(path.join(root, 'effects.json'), { force: true });
      });
    }
    sessions?.stop();
    finishGradleEffects(roots, { environment: process.env });
    return { sent, found: reports(roots) };
  } finally {
    sessions?.stop();
  }
}

function mavenRun(project: string, mode: 'off' | 'on') {
  const classes = (module: string) => path.join(project, module, 'build/classes/java/main');
  const analyzed = MODULES.map((module) => ({
    module: { basedir: path.join(project, module), outputDirectory: classes(module) },
    classpaths: { mainCompile: (NEEDS[module] ?? []).map(classes) },
  }));
  const outputs = MODULES.map((module) => path.join(project, module, 'target', 'nitpicker'));
  outputs.forEach((directory) => mkdirSync(directory, { recursive: true }));
  const sessions = mode === 'off' ? undefined : openBuildSessions();
  try {
    startMavenEffects({ projectRoot: project, environment: process.env, analyzed } as never)();
    return reports(outputs);
  } finally {
    sessions?.stop();
  }
}

describe.skipIf(!enabled)('effects requests in the build session', () => {
  beforeEach((context) => {
    context.skip(!engineOn, 'this job has no engine binary');
  });

  it('reports the same from Gradle and Maven with the session on, off and killed', () => {
    const project = projectWith(FILES);

    const off = gradleRun(project, 'off');
    const on = gradleRun(project, 'on');
    const killed = gradleRun(project, 'killed');

    expect(details(off.found)).toEqual(LOOPS);
    expect([off.sent, on.sent]).toEqual([
      [false, false, false],
      [true, true, true],
    ]);
    expect(on.found).toEqual(off.found);
    expect(killed.found).toEqual(off.found);
    expect(details(mavenRun(project, 'off'))).toEqual(LOOPS);
    expect(mavenRun(project, 'on')).toEqual(mavenRun(project, 'off'));
  }, 600_000);
});
