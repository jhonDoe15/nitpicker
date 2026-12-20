import { afterEach, describe, expect, it } from 'vitest';
import { readTestRuntimeFindings } from '../test-runtime-findings.mts';
import {
  JUNIT_TEST,
  createFakeProjects,
  fakeModule,
  javaSource,
} from '../test-support/fake-jdeps-project.mts';

const fake = createFakeProjects();

afterEach(fake.remove);

const TEST_FILE = 'src/test/java/shop/ModuleTest.java';
const RUNNER = 'org.springframework.boot.test.context.runner.ApplicationContextRunner';

function judge(references: readonly string[]): string[] {
  const root = fake.project({ [TEST_FILE]: javaSource('ModuleTest') });
  const module = fakeModule(root, '', {
    classes: ['shop.Cart'],
    tests: [
      ['shop.ModuleTest', JUNIT_TEST],
      ...references.map((target): [string, string] => ['shop.ModuleTest', target]),
    ],
  });
  return readTestRuntimeFindings(root, { projects: [module] })
    .filter(({ classification }) => classification === 'enforceable')
    .map(({ tool, rule, path: file }) => `${tool}/${rule} ${file}`);
}

describe('no-production-runtime with Spring auto-configurations', () => {
  it.each([
    'org.springframework.boot.autoconfigure.AutoConfigurations',
    'org.springframework.boot.autoconfigure.ImportAutoConfiguration',
  ])('does not report a test that loads auto-configurations through %s', (loader) => {
    expect(judge([RUNNER, loader])).toEqual([]);
  });

  it('keeps reporting a context runner built only from test configuration classes', () => {
    expect(judge([RUNNER, 'shop.TestConfig'])).toEqual([
      `test-runtime/no-production-runtime ${TEST_FILE}`,
    ]);
  });
});
