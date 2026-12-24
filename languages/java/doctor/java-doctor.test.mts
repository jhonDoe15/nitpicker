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
      `11 (${path.join(old, 'bin', 'java')}); nitpicker needs 17 or newer, so \`doctor\` reports ` +
        'a problem; the helper tools built for Java 17 cannot start on it',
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

    expect(checks({})[1]?.found).toBe(
      `${path.join(root, 'mvnw')} has Windows line endings (CRLF), so it cannot start. Convert it ` +
        'to LF and add "mvnw text eol=lf" to .gitattributes, so a checkout keeps it that way.',
    );
  });
});

describe('the versions nitpicker doctor reads for Java', () => {
  it.skipIf(process.platform === 'win32')('reads the pinned version of a wrapper', () => {
    const pinned = mkdtempSync(path.join(root, 'pinned-'));
    writeFileSync(path.join(pinned, 'gradlew'), '#!/bin/sh\n', { mode: 0o755 });
    mkdirSync(path.join(pinned, 'gradle', 'wrapper'), { recursive: true });
    writeFileSync(
      path.join(pinned, 'gradle', 'wrapper', 'gradle-wrapper.properties'),
      'distributionUrl=https\\://services.gradle.org/distributions/gradle-7.4-bin.zip\n',
    );

    const [, build] = javaDoctor({
      projectRoot: pinned,
      config: { preset: 'java' },
      environment: {},
    });

    expect(build).toEqual({
      name: 'gradle',
      status: 'problem',
      found:
        `7.4 (${path.join(pinned, 'gradlew')}, not started); nitpicker needs 7.5 or newer, ` +
        'so the build stops and says which Gradle it needs',
      override: 'NITPICKER_GRADLE',
    });
  });

  it.skipIf(process.platform === 'win32')('reads the Maven a wrapper pins', () => {
    const pinned = mkdtempSync(path.join(root, 'maven-pinned-'));
    writeFileSync(path.join(pinned, 'mvnw'), '#!/bin/sh\n', { mode: 0o755 });
    mkdirSync(path.join(pinned, '.mvn', 'wrapper'), { recursive: true });
    writeFileSync(
      path.join(pinned, '.mvn', 'wrapper', 'maven-wrapper.properties'),
      'distributionUrl=https://repo/apache-maven/3.6.0/apache-maven-3.6.0-bin.zip\n',
    );
    const config = { preset: 'java', java: { buildTool: 'maven' } } as const;

    const [, build] = javaDoctor({ projectRoot: pinned, config, environment: {} });

    expect(build?.found).toBe(
      `3.6.0 (${path.join(pinned, 'mvnw')}, not started); nitpicker needs 3.6.3 or newer, ` +
        'so the build stops and says which Maven it needs',
    );
  });

  it.skipIf(process.platform === 'win32')('takes a newer installed JDK for Error Prone', () => {
    vi.stubEnv('JAVA_HOME', jdkOf('17.0.2'));

    const errorProne = checks({ JAVA_HOME_99_X64: jdkOf('99.0.1') })[2];

    const anyText: unknown = expect.any(String);
    expect(errorProne).toEqual({
      name: 'JDK for Error Prone',
      status: 'ok',
      found: anyText,
      override: 'JAVA_HOME',
    });
  });
});
