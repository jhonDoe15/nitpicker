import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it, vi } from 'vitest';
import { javaDoctor } from './java-doctor.mts';

const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-java-doctor-'));
writeFileSync(path.join(root, 'pom.xml'), '<project/>');

afterAll(() => {
  vi.unstubAllEnvs();
  rmSync(root, { recursive: true, force: true });
});

function checks(environment: Record<string, string>) {
  return javaDoctor({ projectRoot: root, config: { preset: 'java' }, environment });
}

describe('the Java checks of nitpicker doctor', () => {
  it('reports a JDK and a Maven that are not there', () => {
    vi.stubEnv('JAVA_HOME', '');
    vi.stubEnv('PATH', root);

    const [jdk, maven] = checks({ NITPICKER_MAVEN: path.join(root, 'no-mvn') });

    expect(jdk).toMatchObject({ name: 'JDK', status: 'problem', override: 'JAVA_HOME' });
    expect(maven).toMatchObject({ name: 'mvn', status: 'problem', override: 'NITPICKER_MAVEN' });
  });

  it('takes the wrapper of a parent folder before the tool on the path', () => {
    writeFileSync(path.join(root, 'mvnw'), '#!/bin/sh\n');
    const module_ = path.join(root, 'module');
    mkdirSync(module_);

    const [, maven] = javaDoctor({
      projectRoot: module_,
      config: { preset: 'java', java: { buildTool: 'maven' } },
      environment: {},
    });

    expect(maven?.status).toBe('ok');
    expect(maven?.found).toContain('mvnw');
  });

  it.skipIf(process.platform === 'win32')('reports a wrapper with Windows line endings', () => {
    writeFileSync(path.join(root, 'mvnw'), '#!/bin/sh\r\n');

    expect(checks({})[1]?.found).toContain('Windows line endings');
  });
});
