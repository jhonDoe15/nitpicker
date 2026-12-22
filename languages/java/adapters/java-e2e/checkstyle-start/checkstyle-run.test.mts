import { mkdirSync, mkdtempSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { type CheckstyleRun, checkstyleRunOf, removeCheckstyleFolders } from './checkstyle-run.mts';

const runs: CheckstyleRun[] = [];

afterEach(() => {
  removeCheckstyleFolders(runs.splice(0));
});

function folder(name: string): string {
  return mkdtempSync(path.join(tmpdir(), `nitpicker-checkstyle-run-${name}-`));
}

function written(file: string, text: string): void {
  mkdirSync(path.dirname(file), { recursive: true });
  writeFileSync(file, text);
}

function sourceSet(directory: string, files: Readonly<Record<string, string>>): void {
  written(path.join(directory, 'files.txt'), '/p/A.java');
  for (const [name, text] of Object.entries(files)) {
    written(path.join(directory, name), text);
  }
}

const ENGINE_REPORT = { 'checkstyle-engine.xml': '<checkstyle/>' };
const NAMING = 'com.puppycrawl.tools.checkstyle.checks.naming.MethodNameCheck';
const REPORT = {
  findings: [
    { tool: 'pmd', rule: 'X', path: 'A.java', location: { line: 1 }, message: 'pmd' },
    { tool: 'checkstyle', rule: NAMING, path: 'B.java', location: { line: 4 }, message: 'b' },
    {
      tool: 'checkstyle',
      rule: NAMING,
      path: 'A.java',
      location: { line: 2, column: 5 },
      message: 'a',
    },
  ],
};

describe('a Checkstyle run', () => {
  it('reads each Maven source set from the project and the sorted Checkstyle rows', () => {
    const project = folder('project');
    const reportDirectory = folder('reports');
    const target = path.join(project, 'app/target/nitpicker');
    sourceSet(path.join(target, 'checkstyle-config'), { ...ENGINE_REPORT, 'left.txt': '' });
    sourceSet(path.join(target, 'checkstyle-test-config'), {
      ...ENGINE_REPORT,
      'left.txt': '/p/A.java',
    });
    sourceSet(path.join(project, 'app/target/other'), { ...ENGINE_REPORT, 'left.txt': '' });
    sourceSet(path.join(project, 'lib/target/nitpicker/checkstyle-config'), {});
    sourceSet(path.join(project, 'web/target/nitpicker/checkstyle-config'), {
      ...ENGINE_REPORT,
      'files.txt': '',
      'left.txt': '',
    });
    sourceSet(path.join(reportDirectory, 'checkstyle-guards/checkstyleMain'), {});
    const run = checkstyleRunOf(REPORT, { build: { maven: 'mvn' }, project, reportDirectory });
    runs.push(run);

    expect(run).toEqual({
      sets: [
        { name: 'checkstyle-config', ran: 'engine' },
        { name: 'checkstyle-test-config', ran: 'checkstyle' },
        { name: 'checkstyle-config', ran: 'checkstyle' },
        { name: 'checkstyle-config', ran: 'checkstyle' },
      ],
      rows: [`${NAMING} A.java:2:5 a`, `${NAMING} B.java:4:0 b`],
      notices: [],
      folders: [project, reportDirectory],
    });
  });

  it('reads each Gradle source set from the report folder', () => {
    const project = folder('project');
    const reportDirectory = folder('reports');
    const guards = path.join(reportDirectory, 'checkstyle-guards');
    sourceSet(path.join(guards, 'checkstyleMain'), { ...ENGINE_REPORT, 'left.txt': '' });
    sourceSet(path.join(guards, 'checkstyleTest'), { 'left.txt': '' });
    sourceSet(path.join(project, 'checkstyle-config'), { ...ENGINE_REPORT, 'left.txt': '' });
    const run = checkstyleRunOf(
      { findings: [] },
      { build: { gradle: 'gradle' }, project, reportDirectory },
    );
    runs.push(run);

    expect(run.sets).toEqual([
      { name: 'checkstyleMain', ran: 'engine' },
      { name: 'checkstyleTest', ran: 'checkstyle' },
    ]);
    expect(run.rows).toEqual([]);
  });
});
