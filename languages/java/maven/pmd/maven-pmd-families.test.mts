import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { fieldOf, parseJson } from '../../../../shared/values/readers.mts';
import { useTempProjects } from '../../../../shared/test-support/temp-projects.mts';
import { runPmd } from './maven-pmd-families.mts';

const projectWith = useTempProjects('nitpicker-maven-pmd-families-');

function optionsFor(basedir: string, reportDir: string) {
  return {
    reportDir,
    tools: {},
    module: {
      basedir,
      outputDirectory: path.join(basedir, 'target/classes'),
      testOutputDirectory: path.join(basedir, 'target/test-classes'),
      sourceRoots: [path.join(basedir, 'src/main/java')],
      testSourceRoots: [],
      compiler: {},
    },
    classpaths: { mainCompile: [], mainRuntime: [], testCompile: [] },
    configs: {},
    spring: undefined,
  };
}

describe('runPmd', () => {
  it('writes an empty report for a module without Java sources', () => {
    const basedir = projectWith({});
    const reportDir = path.join(basedir, 'target/nitpicker');
    mkdirSync(reportDir, { recursive: true });

    runPmd(optionsFor(basedir, reportDir));

    expect(
      Array.isArray(
        fieldOf(parseJson(readFileSync(path.join(reportDir, 'pmd.sarif'), 'utf8')), 'runs'),
      ),
    ).toBe(true);
  });

  it('drops the log of an earlier PMD run when there are no Java sources now', () => {
    const basedir = projectWith({});
    const reportDir = path.join(basedir, 'target/nitpicker');
    mkdirSync(reportDir, { recursive: true });
    writeFileSync(path.join(reportDir, 'pmd-log.txt'), 'an earlier run');

    runPmd(optionsFor(basedir, reportDir));

    expect(existsSync(path.join(reportDir, 'pmd-log.txt'))).toBe(false);
  });

  it('throws the failure of the shared setup that both families hit', () => {
    const basedir = projectWith({});

    expect(() => {
      runPmd(optionsFor(basedir, path.join(basedir, 'missing/nitpicker')));
    }).toThrow(/ENOENT/u);
  });
});
