import { cpSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { HEAD_POLICY_ENV } from '../../../../../../shared/head-policy.mts';
import { CUSTOM_RULES_ANALYZER } from '../../../../../../shared/custom-rules/settings.mts';
import { findEngine } from '../../../../../../shared/engine/engine-binary.mts';
import { analyzeJavaSnapshot } from '../../../java-runner.mts';

const enabled = process.env['NITPICKER_JAVA_E2E'] === '1';
const engineAvailable = findEngine(process.env) !== undefined;
const gradle = process.env['NITPICKER_GRADLE'] ?? 'gradle';
const maven = process.env['NITPICKER_MAVEN'] ?? 'mvn';
const javaRoot = path.resolve(import.meta.dirname, '../../../..');
const temporary: string[] = [];

const ruleOf = (module: string): string =>
  [
    'id: test-extension',
    'language: java',
    'message: "a JUnit extension"',
    `files: { include: ['${module}/src/**'] }`,
    'match: { kind: ClassDeclaration, subtypeOf: org.junit.jupiter.api.extension.Extension }',
    '',
  ].join('\n');

const extension = (pkg: string): string => `package ${pkg};

import org.junit.jupiter.api.extension.BeforeEachCallback;
import org.junit.jupiter.api.extension.ExtensionContext;

class Timing implements BeforeEachCallback {
  @Override
  public void beforeEach(ExtensionContext context) {
    context.getUniqueId();
  }
}
`;

type Build = {
  readonly name: string;
  readonly fixture: string;
  readonly tests: string;
  readonly pkg: string;
  readonly options: { readonly gradle?: string; readonly maven?: string };
};

const BUILDS: readonly Build[] = [
  {
    name: 'Gradle',
    fixture: path.join(javaRoot, 'adapters/fixtures/multi-project'),
    tests: 'app/src/test/java/demo/app',
    pkg: 'demo.app',
    options: { gradle },
  },
  {
    name: 'Maven',
    fixture: path.join(javaRoot, 'maven/fixtures/multi-module'),
    tests: 'core/src/test/java/demo/core',
    pkg: 'demo.core',
    options: { maven },
  },
];

function projectOf(build: Build): string {
  const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-custom-classpath-'));
  temporary.push(root);
  cpSync(build.fixture, root, { recursive: true });
  mkdirSync(path.join(root, '.nitpicker/rules'), { recursive: true });
  writeFileSync(path.join(root, '.nitpicker/rules/extensions.yaml'), ruleOf(build.tests.split('/')[0] ?? ''));
  writeFileSync(path.join(root, build.tests, 'Timing.java'), extension(build.pkg));
  return root;
}

function policyFile(): string {
  const directory = mkdtempSync(path.join(tmpdir(), 'nitpicker-custom-classpath-policy-'));
  temporary.push(directory);
  const file = path.join(directory, 'policy.json');
  const customRules = {
    sources: ['.nitpicker/rules'],
    digest: 'digest',
    languages: ['java'],
    javaAnalyzer: true,
  };
  writeFileSync(file, JSON.stringify({ preset: 'java', customRules }));
  return file;
}

afterAll(() => {
  for (const directory of temporary) {
    rmSync(directory, { recursive: true, force: true });
  }
});

describe.skipIf(!enabled).each(BUILDS)('java custom rules in a $name build', (build) => {
  it('see the library supertypes of the build classpath', (context) => {
    context.skip(!engineAvailable, 'the custom rules run on the engine');
    const project = projectOf(build);
    const { findings } = analyzeJavaSnapshot(project, {
      ...build.options,
      environment: { ...process.env, [HEAD_POLICY_ENV]: policyFile() },
      policy: { policyRoot: project },
    });

    expect(
      findings
        .filter(({ tool }) => tool === CUSTOM_RULES_ANALYZER)
        .map(({ rule, path: file }) => [rule, file]),
    ).toEqual([['custom/test-extension', `${build.tests}/Timing.java`]]);
  }, 600_000);
});
