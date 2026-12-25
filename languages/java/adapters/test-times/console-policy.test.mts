import { tmpdir } from 'node:os';
import { describe, expect, it } from 'vitest';
import { createJavaAnalyzer } from '../java-analyzer.mts';
import { validateJavaConfig } from '../../catalog/java-config.mts';
import { parseJavaRunnerArguments, JAVA_CONFIGURATION } from '../java-policy.mts';
import { configureRunnerAnalyzer } from '../../../../core/tooling/runner-language/configure/configure-runner.mts';

const ALLOW = [{ contains: 'deprecated driver', paths: ['src/test/**'], reason: 'vendor' }];

function context() {
  return {
    projectRoot: '/p',
    toolRoot: '/t',
    snapshot: 'head',
    projectPolicyRoot: tmpdir(),
    baselineRoot: tmpdir(),
  };
}

describe('the test console allow list in the Java policy', () => {
  it('hands the allow list to the runner and changes the hash', () => {
    const configured = configureRunnerAnalyzer(
      createJavaAnalyzer(),
      {
        testConsole: { allow: ALLOW },
      },
      JAVA_CONFIGURATION,
    );

    const parsed = parseJavaRunnerArguments(configured.createInvocation(context()).args.slice(1));

    expect(parsed.policy.testConsoleAllow).toEqual(ALLOW);
    expect(configured.configurationHash).not.toBe(createJavaAnalyzer().configurationHash);
  });

  it('rejects an allow list argument that is not a JSON array', () => {
    expect(() =>
      parseJavaRunnerArguments(['--project-root', '/p', '--test-console-allow', '{}']),
    ).toThrow('--test-console-allow must be a JSON array');
  });

  it.each(['java', 'kotlin'])('accepts testConsole with the %s preset', (preset) => {
    const testConsole = { allow: [{ contains: 'deprecated driver', reason: 'vendor' }] };

    expect(() => {
      validateJavaConfig({ preset, testConsole });
    }).not.toThrow();
  });
});
