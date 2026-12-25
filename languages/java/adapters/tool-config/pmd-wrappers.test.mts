import { readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../../shared/test-support/temp-projects.mts';
import { writeRulesets } from './pmd-wrappers.mts';

const projectWith = useTempProjects('nitpicker-pmd-wrappers-');

function refsOf(options: { spring: boolean; springData: boolean; reactor: boolean }): {
  main: string[];
  tests: string[];
} {
  const written = writeRulesets({
    module: {
      basedir: '/project',
      sourceRoots: ['src/main/java'],
      testSourceRoots: ['src/test/java'],
    },
    reportDir: projectWith({}),
    configs: {},
    springRules: undefined,
    ...options,
  });
  const names = (file: string): string[] =>
    [...readFileSync(file, 'utf8').matchAll(/(?:ref="[^"]*\/|<exclude name=")([^"/]+)"/gu)].map(
      (match) => String(match[1]),
    );
  return { main: names(written.mainRuleset), tests: names(written.testsRuleset) };
}

describe('writeRulesets', () => {
  it('runs only the plain main and test rulesets without Spring or Reactor', () => {
    expect(refsOf({ reactor: false, spring: false, springData: false })).toEqual({
      main: ['pmd-main-ruleset.xml'],
      tests: ['pmd-test-ruleset.xml'],
    });
  });

  it('adds the Spring rules without the Spring Data ones when the project has no Spring Data', () => {
    expect(refsOf({ spring: true, springData: false, reactor: true })).toEqual({
      main: [
        'pmd-main-ruleset.xml',
        'spring-ruleset.xml',
        'SpringDataRowWriteInLoop',
        'SpringDataNoFlush',
        'SpringDataNoSaveInLoop',
        'SpringDataSaveInLoopHelper',
        'SpringDataNativeQuery',
        'reactor-ruleset.xml',
      ],
      tests: ['pmd-test-ruleset.xml', 'spring-test-ruleset.xml'],
    });
  });

  it('knows Spring Data calls as I/O in a Spring Data project', () => {
    expect(refsOf({ reactor: false, spring: true, springData: true }).main).toEqual([
      'pmd-main-ruleset.xml',
      'IoCallInLoop',
      'IoCallInLoop',
      'spring-ruleset.xml',
    ]);
  });

  it('excludes the files and folders of a main root that holds the test folder', () => {
    const basedir = projectWith({ 'Main.java': '', 'demo/A.java': '', 'tests/T.java': '' });
    const { testsRuleset } = writeRulesets({
      reactor: false,
      module: { basedir, sourceRoots: [basedir], testSourceRoots: [path.join(basedir, 'tests')] },
      reportDir: projectWith({}),
      configs: {},
      spring: false,
      springData: false,
      springRules: undefined,
    });
    const patterns = [
      ...readFileSync(testsRuleset, 'utf8').matchAll(/<exclude-pattern>(.*)<\/exclude-pattern>/gu),
    ].map((match) => new RegExp(`^(?:${String(match[1])})$`, 'u'));
    const excluded = ['Main.java', 'demo/A.java', 'tests/T.java'].filter((file) =>
      patterns.some((pattern) => pattern.test(path.join(basedir, file))),
    );
    expect(excluded).toEqual(['Main.java', 'demo/A.java']);
  });
});
