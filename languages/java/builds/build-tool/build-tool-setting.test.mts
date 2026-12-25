import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { validateConfig } from '../../../../core/configuration/validate.mts';
import { loadConfig } from '../../../../core/configuration/config.mts';
import { detectJavaBuild, describeJavaBuild } from '../../catalog/java-build.mts';
import { parseJavaRunnerArguments, JAVA_CONFIGURATION } from '../../adapters/java-policy.mts';
import { validateJavaBuildSetting } from '../../catalog/settings/build-tool-setting.mts';
import { configureRunnerAnalyzer } from '../../../../core/tooling/runner-language/configure/configure-runner.mts';

const roots: string[] = [];

function project(files: readonly string[], config?: unknown): string {
  const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-build-tool-'));
  roots.push(root);
  for (const name of files) {
    writeFileSync(path.join(root, name), '');
  }
  if (config !== undefined) {
    writeFileSync(path.join(root, 'nitpicker.config.json'), JSON.stringify(config));
  }
  return root;
}

afterEach(() => {
  for (const root of roots.splice(0)) {
    rmSync(root, { recursive: true, force: true });
  }
});

describe('java.analyzeGeneratedSources', () => {
  it('accepts a boolean and rejects anything else', () => {
    const config = { preset: 'java', java: { analyzeGeneratedSources: true } };

    expect(validateConfig(config)).toEqual(config);
    expect(() => {
      validateJavaBuildSetting({ preset: 'java', java: { analyzeGeneratedSources: 'yes' } });
    }).toThrow(/"java.analyzeGeneratedSources" must be true or false/);
  });

  it('reaches the runner as --analyze-generated-sources', () => {
    const base = {
      name: 'java',
      configurationHash: 'hash',
      createInvocation: () => ({ args: [] }),
    };
    const { args } = configureRunnerAnalyzer(
      base,
      {
        java: { analyzeGeneratedSources: true },
      },
      JAVA_CONFIGURATION,
    ).createInvocation({ projectRoot: '.', toolRoot: '.' });

    expect(args.slice(0, 2)).toEqual(['--analyze-generated-sources', 'true']);
  });
});

describe('java.neverReturns', () => {
  it('accepts <class>.<method> names', () => {
    const config = { preset: 'java', java: { neverReturns: ['com.example.web.Responses.fail'] } };

    expect(validateConfig(config)).toEqual(config);
  });

  it.each([['com.example.Responses.fail'], [['fail']], [[3]]])(
    'rejects %j, which is not a list of <class>.<method> names',
    (neverReturns) => {
      expect(() => {
        validateJavaBuildSetting({ preset: 'java', java: { neverReturns } });
      }).toThrow(/"java.neverReturns" must be an array of "<class>.<method>" names/);
    },
  );

  it('reaches the runner as --never-returns and into the policy', () => {
    const base = {
      name: 'java',
      configurationHash: 'hash',
      createInvocation: () => ({ args: [] }),
    };
    const names = ['com.example.web.Responses.fail'];
    const { args } = configureRunnerAnalyzer(
      base,
      {
        java: { analyzeGeneratedSources: false, neverReturns: names },
      },
      JAVA_CONFIGURATION,
    ).createInvocation({ projectRoot: '.', toolRoot: '.' });

    expect(
      parseJavaRunnerArguments(['--project-root', '.', ...args]).policy['neverReturns'],
    ).toEqual(names);
    expect(
      parseJavaRunnerArguments(['--project-root', '.']).policy['neverReturns'],
    ).toBeUndefined();
    expect(() =>
      parseJavaRunnerArguments(['--project-root', '.', '--never-returns', '[3]']),
    ).toThrow('--never-returns must be a JSON array of strings');
  });
});

describe('java.buildTool', () => {
  it.each(['java', 'kotlin'])('is accepted with the %s preset', (preset) => {
    const config = { preset, java: { buildTool: 'maven' } };

    expect(validateConfig(config)).toEqual(config);
  });

  it.each([
    [
      { preset: 'java', java: { buildTool: 'ant' } },
      /"java.buildTool" must be one of: maven, gradle/,
    ],
    [{ preset: 'java', java: { build: 'maven' } }, /unknown key "java.build"/],
    [{ preset: 'java', java: 'maven' }, /"java" must be an object/],
    [{ preset: 'python', java: { buildTool: 'maven' } }, /"java" is only supported with/],
  ])('rejects %j', (config, message) => {
    expect(() => {
      validateJavaBuildSetting(config);
    }).toThrow(message);
  });

  it('overrides the detection in both directions', () => {
    const root = project(['pom.xml', 'build.gradle', 'gradlew']);

    expect(detectJavaBuild(root)).toBe('gradle');
    expect(detectJavaBuild(root, 'maven')).toBe('maven');
    expect(detectJavaBuild(root, 'gradle')).toBe('gradle');
  });

  it('explains which wrapper decided when both builds exist', () => {
    expect(describeJavaBuild(project(['pom.xml', 'build.gradle', 'gradlew']))).toEqual({
      tool: 'gradle',
      both: true,
      reason: 'gradlew exists',
    });
    expect(describeJavaBuild(project(['pom.xml', 'build.gradle', 'mvnw'])).tool).toBe('maven');
    expect(describeJavaBuild(project(['pom.xml'])).both).toBe(false);
  });

  it('is a setup error when the configured build file is missing', () => {
    const missingPom = project(['build.gradle'], { preset: 'java', java: { buildTool: 'maven' } });
    const missingGradle = project(['pom.xml'], { preset: 'java', java: { buildTool: 'gradle' } });

    expect(() => loadConfig(missingPom)).toThrow(
      /"java.buildTool" is "maven", but .* has no pom.xml\. .*"gradle" or remove it/,
    );
    expect(() => loadConfig(missingGradle)).toThrow(/has no settings.gradle or/);
  });

  it('loads when the configured build file exists', () => {
    const root = project(['pom.xml', 'build.gradle'], {
      preset: 'java',
      java: { buildTool: 'maven' },
    });

    expect(loadConfig(root).java).toEqual({ buildTool: 'maven' });
  });

  it('reaches the runner as --build-tool and into the policy', () => {
    const base = {
      name: 'java',
      configurationHash: 'hash',
      createInvocation: () => ({ args: [] }),
    };
    const plain = configureRunnerAnalyzer(
      base,
      { java: { analyzeGeneratedSources: false } },
      JAVA_CONFIGURATION,
    );
    const pinned = configureRunnerAnalyzer(
      base,
      {
        java: { buildTool: 'maven', analyzeGeneratedSources: false },
      },
      JAVA_CONFIGURATION,
    );
    const { args } = pinned.createInvocation({ projectRoot: '.', toolRoot: '.' });

    expect(args.slice(0, 2)).toEqual(['--build-tool', 'maven']);
    expect(pinned.configurationHash).not.toBe(plain.configurationHash);
    expect(parseJavaRunnerArguments(['--project-root', '.', ...args]).policy['buildTool']).toBe(
      'maven',
    );
    expect(() => parseJavaRunnerArguments(['--project-root', '.', '--build-tool', 'ant'])).toThrow(
      /--build-tool must be one of: maven, gradle/,
    );
  });
});
