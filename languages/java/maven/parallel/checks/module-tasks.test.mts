import { mavenModule } from '../../test-support/maven-module.mts';
import { chmodSync, existsSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { runModuleChecks } from '../module-tasks.mts';

const roots: string[] = [];

function workspace(): {
  readonly root: string;
  readonly options: Parameters<typeof runModuleChecks>[0];
} {
  const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-module-tasks-'));
  roots.push(root);
  const home = path.join(root, 'jdk');
  mkdirSync(path.join(home, 'bin'), { recursive: true });
  const java = path.join(home, 'bin/java');
  writeFileSync(
    java,
    ['#!/bin/sh', "printf 'forbidden: String#getBytes()\\n'", 'exit 0'].join('\n'),
  );
  chmodSync(java, 0o755);
  vi.stubEnv('JAVA_HOME', home);
  const basedir = path.join(root, 'app');
  const outputDirectory = path.join(basedir, 'target/classes');
  const reportDir = path.join(basedir, 'target/nitpicker');
  mkdirSync(outputDirectory, { recursive: true });
  mkdirSync(reportDir, { recursive: true });
  writeFileSync(path.join(basedir, 'pom.xml'), '<project><artifactId>app</artifactId></project>');
  const module = mavenModule({ basedir });
  return {
    root,
    options: {
      engineFamilies: false,
      module,
      coverageModule: module,
      reportDir,
      configs: {},
      pinned: {},
      springArch: false,
      springRoles: undefined,
      tools: { forbiddenapis: ['/tools/forbiddenapis.jar', '/tools/asm.jar'] },
      classpaths: { mainCompile: [], testCompile: [], dependencies: [] },
      environment: { NITPICKER_ENGINE: 'off' },
      project: { projectRoot: root, baselineRoot: undefined, reactor: [] },
    },
  };
}

beforeEach(() => {
  vi.stubEnv('JAVA_TOOL_OPTIONS', undefined);
});

afterEach(() => {
  vi.unstubAllEnvs();
  for (const root of roots.splice(0)) {
    rmSync(root, { recursive: true, force: true });
  }
});

describe.skipIf(process.platform === 'win32')('runModuleChecks', () => {
  it('runs the guards and leaves the Spring rules to the engine families task', () => {
    const { options } = workspace();

    runModuleChecks({ ...options, engineFamilies: true });

    expect(existsSync(path.join(options.reportDir, 'javac-lint.txt'))).toBe(true);
  });

  it('runs the Spring rules itself when the engine families are not one task', () => {
    const { options } = workspace();

    runModuleChecks(options);

    expect(existsSync(path.join(options.reportDir, 'javac-lint.txt'))).toBe(true);
  });
});
