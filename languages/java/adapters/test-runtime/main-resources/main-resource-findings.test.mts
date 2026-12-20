import { afterEach, describe, expect, it } from 'vitest';
import { readTestRuntimeFindings } from '../test-runtime-findings.mts';
import type { JavaFinding } from '../../typed/java-values.mts';
import {
  JUNIT_TEST,
  createFakeProjects,
  fakeModule,
  javaSource,
} from '../test-support/fake-jdeps-project.mts';

const fake = createFakeProjects();

afterEach(fake.remove);

const NO_PRODUCTION = 'test-runtime/no-production-runtime';
const LOADS_CHANGELOG = javaSource(
  'ChangelogTest',
  '\n  void applies() { new SchemaRunner("classpath:db/changelog/root.xml"); }\n',
);
const CHANGELOG = 'db/changelog/root.xml';

function judge(
  files: Record<string, string>,
  qualifier: string,
  resourceRoots: readonly string[] | undefined,
): string[] {
  const root = fake.project(files);
  const module = fakeModule(root, qualifier, {
    classes: ['shop.Cart'],
    tests: [['shop.ChangelogTest', JUNIT_TEST]],
  });
  const findings: JavaFinding[] = readTestRuntimeFindings(root, {
    projects: [{ ...module, resourceRoots }],
  });
  return findings
    .filter(({ classification }) => classification === 'enforceable')
    .map(({ tool, rule, path: file }) => `${tool}/${rule} ${file}`);
}

const TEST_FILE = 'src/test/java/shop/ChangelogTest.java';

describe('no-production-runtime with main resources named in strings', () => {
  it('does not report a test that loads a main resource', () => {
    expect(
      judge(
        { [`src/main/resources/${CHANGELOG}`]: '<changelog/>', [TEST_FILE]: LOADS_CHANGELOG },
        '',
        ['src/main/resources'],
      ),
    ).toEqual([]);
  });

  it('keeps reporting when a test copy of the resource shadows the main one', () => {
    expect(
      judge(
        {
          [`src/main/resources/${CHANGELOG}`]: '<changelog/>',
          [`src/test/resources/${CHANGELOG}`]: '<test-changelog/>',
          [TEST_FILE]: LOADS_CHANGELOG,
        },
        '',
        ['src/main/resources'],
      ),
    ).toEqual([`${NO_PRODUCTION} ${TEST_FILE}`]);
  });

  it('keeps reporting when the resource exists in no root', () => {
    expect(judge({ [TEST_FILE]: LOADS_CHANGELOG }, '', ['src/main/resources'])).toEqual([
      `${NO_PRODUCTION} ${TEST_FILE}`,
    ]);
  });

  it('keeps reporting when the module has no main resource roots', () => {
    expect(
      judge(
        { [`src/main/resources/${CHANGELOG}`]: '<changelog/>', [TEST_FILE]: LOADS_CHANGELOG },
        '',
        undefined,
      ),
    ).toEqual([`${NO_PRODUCTION} ${TEST_FILE}`]);
  });

  it('uses the resource roots of each module in a multi-module build', () => {
    const root = fake.project({
      'api/src/main/resources/db/changelog/root.xml': '<changelog/>',
      'api/src/test/java/shop/ChangelogTest.java': LOADS_CHANGELOG,
    });
    const projects = [
      {
        ...fakeModule(root, 'api', {
          classes: ['shop.Api'],
          tests: [['shop.ChangelogTest', JUNIT_TEST]],
        }),
        resourceRoots: ['api/src/main/resources'],
      },
      {
        ...fakeModule(root, 'core', { classes: ['shop.Cart'] }),
        resourceRoots: ['core/src/main/resources'],
      },
    ];

    expect(enforcedOf(readTestRuntimeFindings(root, { projects }))).toEqual([]);
  });

  it('keeps reporting the same multi-module test when its own module has no such resource', () => {
    const root = fake.project({
      'api/src/main/resources/db/changelog/root.xml': '<changelog/>',
      'api/src/test/java/shop/ChangelogTest.java': LOADS_CHANGELOG,
    });
    const projects = [
      {
        ...fakeModule(root, 'api', {
          classes: ['shop.Api'],
          tests: [['shop.ChangelogTest', JUNIT_TEST]],
        }),
        resourceRoots: ['core/src/main/resources'],
      },
    ];

    expect(enforcedOf(readTestRuntimeFindings(root, { projects }))).toEqual([
      'test-runtime/no-production-runtime api/src/test/java/shop/ChangelogTest.java',
    ]);
  });

  it('keeps a test copy in a Kotlin-only test root as the shadow', () => {
    const root = fake.project({
      [`src/main/resources/${CHANGELOG}`]: '<changelog/>',
      [`src/it/resources/${CHANGELOG}`]: '<test-changelog/>',
      'src/it/kotlin/shop/ChangelogTest.kt': LOADS_CHANGELOG,
    });
    const module = fakeModule(root, '', {
      classes: ['shop.Cart'],
      tests: [['shop.ChangelogTest', JUNIT_TEST]],
    });
    const projects = [
      {
        ...module,
        testSourceRoots: [],
        kotlinTestSourceRoots: ['src/it/kotlin'],
        resourceRoots: ['src/main/resources'],
      },
    ];

    expect(enforcedOf(readTestRuntimeFindings(root, { projects }))).toEqual([
      'test-runtime/no-production-runtime src/it/kotlin/shop/ChangelogTest.kt',
    ]);
  });

  it('does not crash on a main resource root outside the project', () => {
    expect(judge({ [TEST_FILE]: LOADS_CHANGELOG }, '', ['../elsewhere/resources'])).toEqual([
      `${NO_PRODUCTION} ${TEST_FILE}`,
    ]);
  });
});

function enforcedOf(findings: JavaFinding[]): string[] {
  return findings
    .filter(({ classification }) => classification === 'enforceable')
    .map(({ tool, rule, path: file }) => `${tool}/${rule} ${file}`);
}
