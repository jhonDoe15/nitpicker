import { spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, readdirSync, readFileSync, rmSync } from 'node:fs';
import path from 'node:path';
import { beforeEach, describe, expect, it } from 'vitest';
import { findEngine } from '../../../../../shared/engine/engine-binary.mts';
import { openBuildSessions } from '../../../../../shared/engine/module/session/build-sessions.mts';
import { useTempProjects } from '../../../../../shared/test-support/temp-projects.mts';
import { fieldOf, listOf, parseJson, textOf } from '../../../../../shared/values/readers.mts';
import {
  EFFECTS_ENGINE_REQUEST,
  startGradleEffects,
} from '../../../builds/effects/gradle-effects.mts';
import { INIT_SCRIPT } from '../../../catalog/java-build.mts';
import { startMavenEffects } from '../../../maven/effects/maven-effects-engine.mts';
import { mavenModule } from '../../../maven/test-support/maven-module.mts';

const enabled = process.env['NITPICKER_JAVA_E2E'] === '1';
const engineOn = findEngine(process.env) !== undefined;
const gradle = process.env['NITPICKER_GRADLE'] ?? 'gradle';
const MODULES = ['lib', 'core', 'app', 'web'];
const NEEDS: Readonly<Record<string, readonly string[]>> = {
  lib: [],
  core: ['lib'],
  app: ['core'],
  web: ['app', 'core'],
};
const LOOPS = [
  'Service.all|Store.read()>Client.queryForObject()',
  'Page.render|Service.one()>Store.read()>Client.queryForObject()',
];

const RELOCATED = `tasks.jar {
  destinationDirectory = layout.buildDirectory.dir('dist')
  archiveBaseName = 'shared-tests'
}
`;
const CONSUMES_CORE_JAR =
  "evaluationDependsOn(':core')\ndependencies { implementation files(project(':core').tasks.named('jar')) }\n";

const FILES = {
  'settings.gradle': "include 'lib', 'core', 'app', 'web'\n",
  'lib/build.gradle': "plugins { id 'java-library' }\n",
  'core/build.gradle': `plugins { id 'java-library' }\ndependencies { implementation project(':lib') }\n${RELOCATED}`,
  'app/build.gradle': `plugins { id 'java-library' }\n${CONSUMES_CORE_JAR}`,
  'web/build.gradle': `plugins { id 'java-library' }\n${CONSUMES_CORE_JAR}dependencies { implementation project(':app') }\n`,
  'lib/src/main/java/org/springframework/jdbc/core/JdbcOperations.java': `package org.springframework.jdbc.core;
public interface JdbcOperations {
  Object queryForObject(String sql);
}
`,
  'lib/src/main/java/acme/Client.java': `package acme;
public class Client implements org.springframework.jdbc.core.JdbcOperations {
  public Object queryForObject(String sql) { return sql; }
}
`,
  'core/src/main/java/c/Store.java': `package c;
public class Store {
  private final acme.Client client = new acme.Client();
  public void read(int id) { client.queryForObject("select " + id); }
}
`,
  'app/src/main/java/a/Service.java': `package a;
import c.Store;
public class Service {
  public void all(Store store, int[] ids) {
    for (int id : ids) { store.read(id); }
  }
  public void one(Store store) { store.read(1); }
}
`,
  'web/src/main/java/w/Page.java': `package w;
import a.Service;
import c.Store;
public class Page {
  public void render(Service service, java.util.List<Store> stores) {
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
    const request = parseJson(readFileSync(path.join(root, EFFECTS_ENGINE_REQUEST), 'utf8'));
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
      for (const root of roots) {
        rmSync(path.join(root, 'effects.json'), { force: true });
      }
    }
    sessions?.stop();
    const beforeRead = roots.filter((root) => existsSync(path.join(root, 'effects.json'))).length;
    startGradleEffects(roots, { environment: process.env })();
    return { sent, beforeRead, found: reports(roots) };
  } finally {
    sessions?.stop();
  }
}

function answers(directory: string | undefined): number {
  if (directory === undefined) {
    return 0;
  }
  const files = readdirSync(directory, { recursive: true }).map(String);
  return files.filter((file) => file.endsWith('.answer.json')).length;
}

function mavenRun(project: string, mode: 'off' | 'on') {
  const classes = (module: string) => path.join(project, module, 'build/classes/java/main');
  const analyzed = MODULES.map((module) => ({
    module: mavenModule({
      basedir: path.join(project, module),
      outputDirectory: classes(module),
    }),
    classpaths: {
      mainCompile: (NEEDS[module] ?? []).map(classes),
      mainRuntime: [],
      testCompile: [],
      testRuntime: [],
    },
  }));
  const outputs = MODULES.map((module) => path.join(project, module, 'target', 'nitpicker'));
  for (const directory of outputs) {
    mkdirSync(directory, { recursive: true });
  }
  const sessions = mode === 'off' ? undefined : openBuildSessions();
  try {
    startMavenEffects({ projectRoot: project, environment: process.env, analyzed })();
    return { answered: answers(sessions?.directory), found: reports(outputs) };
  } finally {
    sessions?.stop();
  }
}

describe.skipIf(!enabled)('effects requests in the build session', () => {
  beforeEach((context) => {
    context.skip(!engineOn, 'this job has no engine binary');
  });

  it('reports from Gradle the same with the session on, off and killed', () => {
    const project = projectWith(FILES);

    const off = gradleRun(project, 'off');
    const on = gradleRun(project, 'on');
    const killed = gradleRun(project, 'killed');

    expect(details(off.found)).toEqual(LOOPS);
    expect([off.sent, on.sent]).toEqual([MODULES.map(() => false), MODULES.map(() => true)]);
    expect([off.beforeRead, on.beforeRead]).toEqual([0, MODULES.length]);
    expect(on.found).toEqual(off.found);
    expect(killed.found).toEqual(off.found);
  }, 180_000);

  it('reports from the Maven path the same with the session on and off', () => {
    const project = projectWith(FILES);
    compiled(project, []);

    const off = mavenRun(project, 'off');
    const on = mavenRun(project, 'on');

    expect(details(off.found)).toEqual(LOOPS);
    expect(on.answered).toBe(MODULES.length);
    expect(on.found).toEqual(off.found);
  }, 180_000);
});
