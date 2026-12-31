import { writeFileSync } from 'node:fs';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import {
  PICK_SOURCE,
  UNCOVERED_ELSE,
  rulesOf,
  runArea,
  createRunnerProjects,
} from '../test-support/runner-project.mts';
import { linkSentence } from '../../test-support/link-sentence.mts';
import type { Finding } from '../../static-checks/shared.mts';
import { fieldOf } from '../../../../../shared/values/readers.mts';

const projects = createRunnerProjects();

const TSCONFIG = {
  compilerOptions: { strict: true, esModuleInterop: true, types: ['jest', 'node'] },
};

const SAYS_YES = "it('says yes', () => {\n  expect(pick(true)).toBe('yes');\n});\n";

const NEST_JEST = {
  moduleFileExtensions: ['js', 'json', 'ts'],
  rootDir: 'src',
  testRegex: '.*\\.spec\\.ts$',
  transform: { '^.+\\.(t|j)s$': 'ts-jest' },
  testEnvironment: 'node',
};

function jestProject(
  testText: string,
  jest: object | undefined = { preset: 'ts-jest', testEnvironment: 'node' },
  test = 'jest',
): string {
  return projects.project({
    'package.json': { name: 'p', private: true, scripts: { test }, jest },
    'tsconfig.json': TSCONFIG,
    'src/main/pick.ts': PICK_SOURCE,
    'test/pick.test.ts': `import { pick } from '../src/main/pick';\n${testText}`,
  });
}

function uncoveredBranch(findings: readonly Finding[]): string | undefined {
  return findings.find(({ rule }) => rule === 'changed-branch-coverage')?.message;
}

afterEach(() => {
  projects.remove();
});

describe('coverage on a Jest project', () => {
  it('runs the tests with Jest and reports the arm no test takes', async () => {
    const findings = await runArea('coverage', jestProject(SAYS_YES));

    expect(uncoveredBranch(findings)).toMatch(UNCOVERED_ELSE);
    expect(
      fieldOf(
        findings.find(({ identity }) => identity === 'test-count'),
        'metric',
      ),
    ).toEqual({
      name: 'testCount',
      value: 1,
    });
  });

  it('runs on a ts-jest project whose files of types Jest leaves out of its report', async () => {
    const root = projects.project({
      'package.json': { name: 'p', private: true, scripts: { test: 'jest' } },
      'jest.config.json': { preset: 'ts-jest', testEnvironment: 'node' },
      'tsconfig.json': TSCONFIG,
      'src/main/pick.ts': PICK_SOURCE,
      'src/main/types.ts': 'export type Flag = boolean;\n',
      'test/pick.test.ts': `import { pick } from '../src/main/pick';\n${SAYS_YES}`,
    });

    const findings = await runArea('coverage', root);

    expect(uncoveredBranch(findings)).toMatch(UNCOVERED_ELSE);
    expect(rulesOf(findings).filter((rule) => rule.startsWith('tool-error'))).toEqual([]);
  });

  it('reports the coverage of a NestJS project whose Jest rootDir is the source folder', async () => {
    const root = projects.project({
      'package.json': { name: 'p', private: true, scripts: { test: 'jest' }, jest: NEST_JEST },
      'tsconfig.json': TSCONFIG,
      'src/main/pick.ts': PICK_SOURCE,
      'src/main/pick.spec.ts': `import { pick } from './pick';\n${SAYS_YES}`,
    });

    const findings = await runArea('coverage', root);

    expect(uncoveredBranch(findings)).toMatch(UNCOVERED_ELSE);
  });

  it('reports the coverage of a Jest config that lists projects', async () => {
    const unit = { displayName: 'unit', preset: 'ts-jest', testEnvironment: 'node' };

    const findings = await runArea(
      'coverage',
      jestProject(SAYS_YES, { projects: [unit] }, 'jest --selectProjects unit'),
    );

    expect(uncoveredBranch(findings)).toMatch(UNCOVERED_ELSE);
  });

  it.each([
    [
      'the config',
      { preset: 'ts-jest', coveragePathIgnorePatterns: ['/node_modules/', '/src/main/'] },
      'jest',
    ],
    [
      'a project',
      {
        projects: [
          {
            displayName: 'unit',
            preset: 'ts-jest',
            testEnvironment: 'node',
            coveragePathIgnorePatterns: ['/src/main/'],
          },
        ],
      },
      'jest',
    ],
    ['the test script', undefined, 'jest --coveragePathIgnorePatterns /node_modules/ /src/main/'],
  ])(
    'measures the sources that coveragePathIgnorePatterns in %s leaves out',
    async (_, jest, test) => {
      const root = jestProject(SAYS_YES, jest, test);
      writeFileSync(path.join(root, 'src/other.ts'), 'export const other = 1;\n');

      const findings = await runArea('coverage', root);

      expect(uncoveredBranch(findings)).toMatch(UNCOVERED_ELSE);
    },
  );

  it('fails instead of passing when a setup file in the sources keeps Jest from measuring it', async () => {
    const root = jestProject(SAYS_YES, {
      preset: 'ts-jest',
      testEnvironment: 'node',
      setupFilesAfterEnv: ['<rootDir>/src/main/setup.ts'],
    });
    writeFileSync(path.join(root, 'src/main/setup.ts'), 'export const ready = true;\n');

    await expect(runArea('coverage', root)).rejects.toThrow(
      /^Jest left source files out of coverage, such as src\/main\/setup\.ts\. /u,
    );
  });

  it('fails instead of passing when Jest instruments none of the source files', async () => {
    const root = jestProject(SAYS_YES, { projects: ['<rootDir>/test'] });
    writeFileSync(
      path.join(root, 'test/jest.config.js'),
      "module.exports = { preset: 'ts-jest', testEnvironment: 'node' };\n",
    );

    await expect(runArea('coverage', root)).rejects.toThrow(
      new Error(
        "Jest collected no coverage for the project's source files, such as src/main/pick.ts. " +
          'Jest only instruments files inside the rootDir of the config that runs the test ' +
          `(the global rootDir is ${root}). ` +
          "Make the project's Jest config, or each of its projects, use a rootDir that holds the sources. " +
          linkSentence('jestNoCoverage'),
      ),
    );
  });

  it('names the failing Jest test', async () => {
    const findings = await runArea(
      'coverage',
      jestProject("it('says no', () => {\n  expect(pick(true)).toBe('no');\n});\n"),
    );

    expect(rulesOf(findings)).toEqual(['tool-error:tests-failed']);
    expect(findings[0]?.message).toMatch(
      /^.*test\/pick\.test\.ts:3 > says no: .*expect\(received\)\.toBe.*$/su,
    );
  });

  it('says so when the Jest config finds none of the test files', async () => {
    const findings = await runArea(
      'coverage',
      jestProject(SAYS_YES, {
        preset: 'ts-jest',
        testMatch: ['**/*.check.ts'],
      }),
    );

    expect(findings).toEqual([
      {
        tool: 'coverage',
        rule: 'tests-not-run',
        path: 'test/pick.test.ts',
        identity: 'tests-not-run',
        message:
          'Jest ran no tests, but nitpicker sees test files such as test/pick.test.ts. ' +
          'Make the project\'s Jest config find them, or set "tools.tests.runner" in ' +
          `nitpicker.config.json to the runner they are written for.`,
        classification: 'tool-error',
      },
    ]);
  });
});
