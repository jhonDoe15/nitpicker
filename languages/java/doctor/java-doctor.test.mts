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

function jdkOf(version: string): string {
  const home = mkdtempSync(path.join(root, 'jdk-'));
  mkdirSync(path.join(home, 'bin'));
  writeFileSync(
    path.join(home, 'bin', 'java'),
    `#!/bin/sh\necho 'openjdk version "${version}"' >&2\n`,
    {
      mode: 0o755,
    },
  );
  return home;
}

describe('the Java checks of nitpicker doctor', () => {
  it.skipIf(process.platform === 'win32')('takes JDK 17 and refuses an older one', () => {
    vi.stubEnv('JAVA_HOME', jdkOf('17.0.2'));
    expect(checks({})[0]?.status).toBe('ok');

    const old = jdkOf('11.0.1');
    vi.stubEnv('JAVA_HOME', old);
    expect(checks({})[0]?.found).toBe(
      `JDK 11 (${path.join(old, 'bin', 'java')}); nitpicker needs 17 or newer`,
    );
  });

  it.skipIf(process.platform === 'win32')('finds an executable Gradle wrapper', () => {
    const gradle = mkdtempSync(path.join(root, 'gradle-'));
    writeFileSync(path.join(gradle, 'gradlew'), '#!/bin/sh\n', { mode: 0o755 });

    const [, build] = javaDoctor({
      projectRoot: gradle,
      config: { preset: 'java' },
      environment: {},
    });

    expect(build).toEqual({
      name: 'gradle',
      status: 'ok',
      found: `${path.join(gradle, 'gradlew')}, not started`,
      override: 'NITPICKER_GRADLE',
    });
  });

  it('reports a JDK and a Maven that are not there', () => {
    vi.stubEnv('JAVA_HOME', '');
    vi.stubEnv('PATH', root);

    const [jdk, maven] = checks({ NITPICKER_MAVEN: path.join(root, 'no-mvn') });

    const anyText: unknown = expect.any(String);
    const problem = { status: 'problem', found: anyText };
    expect(jdk).toEqual({ ...problem, name: 'JDK', override: 'JAVA_HOME' });
    expect(maven).toEqual({ ...problem, name: 'mvn', override: 'NITPICKER_MAVEN' });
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

    expect(maven).toEqual({
      name: 'mvn',
      status: 'ok',
      found: `${path.join(root, 'mvnw')}, not started`,
      override: 'NITPICKER_MAVEN',
    });
  });

  it.skipIf(process.platform === 'win32')('reports a wrapper with Windows line endings', () => {
    writeFileSync(path.join(root, 'mvnw'), '#!/bin/sh\r\n');

    const script = path.join(root, 'mvnw');
    expect(checks({})[1]).toEqual({
      name: 'mvn',
      status: 'problem',
      found:
        `${script} has Windows line endings (CRLF), so it cannot start. Convert it to LF and add ` +
        '"mvnw text eol=lf" to .gitattributes, so a checkout keeps it that way.',
      override: 'NITPICKER_MAVEN',
    });
  });
});
