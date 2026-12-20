import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../../shared/test-support/temp-projects.mts';
import { ingestCheckstyle } from '../../ingest/formatting/checkstyle.mts';
import {
  checkstyleXml,
  escaped,
  fileElements,
  mergeReports,
  readReportWithEngine,
  reportBody,
} from './checkstyle-xml.mts';

const projectWith = useTempProjects('nitpicker-checkstyle-xml-');

const ROW = {
  file: '/p/A.java',
  source: 'com.puppycrawl.tools.checkstyle.checks.naming.MethodNameCheck',
  line: 3,
  column: 7,
  message: "Method name 'X' must match pattern '^[a-z]$'.",
};

describe('escaped', () => {
  it('escapes markup and keeps entity references as written', () => {
    expect(escaped(`a<b>"c"'d' & e &amp; &#38; &#x26;`)).toBe(
      'a&lt;b&gt;&quot;c&quot;&apos;d&apos; &amp; e &amp; &#38; &#x26;',
    );
  });

  it('writes control characters as references', () => {
    expect(escaped('a\u0001b\tc\r\nd\u0085')).toBe('a&#x1;b&#x9;c&#10;d&#x85;');
  });
});

describe('fileElements', () => {
  it('lists every file and leaves out the column when there is none', () => {
    const xml = checkstyleXml(
      '13.5.0',
      fileElements(['/p/A.java', '/p/B.java'], [ROW, { ...ROW, line: 1, column: 0 }]),
    );
    const finding = {
      tool: 'checkstyle',
      rule: ROW.source,
      path: 'p/A.java',
      message: ROW.message,
      classification: 'enforceable',
    };
    expect(ingestCheckstyle(xml, { root: '/' }).findings).toEqual([
      { ...finding, identity: 'checkstyle:8b1ed308e6a54ee6', location: { line: 3, column: 7 } },
      { ...finding, identity: 'checkstyle:8b1ed308e6a54ee6#2', location: { line: 1 } },
    ]);
    expect(reportBody(xml).split('\n').slice(-2)).toEqual(['<file name="/p/B.java">', '</file>']);
  });
});

describe('mergeReports', () => {
  it('adds the engine files to the Checkstyle report', () => {
    const root = projectWith({});
    const report = path.join(root, 'checkstyle.xml');
    const engine = path.join(root, 'checkstyle-engine.xml');
    writeFileSync(
      report,
      '<?xml version="1.0"?>\n<checkstyle version="13.5.0">\n<file name="/p/C.java">\n</file>\n</checkstyle>\n',
    );
    writeFileSync(engine, checkstyleXml('13.5.0', fileElements(['/p/A.java'], [ROW])));
    mergeReports(report, engine);
    const merged = readFileSync(report, 'utf8');
    expect(reportBody(merged).split('\n').slice(0, 2)).toEqual([
      '<file name="/p/C.java">',
      '</file>',
    ]);
    expect(ingestCheckstyle(merged, { root: '/' }).findings.map((finding) => finding.path)).toEqual(
      ['p/A.java'],
    );
  });

  it('leaves a report Checkstyle could not finish as it is', () => {
    const root = projectWith({});
    const report = path.join(root, 'checkstyle.xml');
    const engine = path.join(root, 'checkstyle-engine.xml');
    writeFileSync(report, '');
    writeFileSync(engine, checkstyleXml('13.5.0', fileElements(['/p/A.java'], [ROW])));
    mergeReports(report, engine);
    expect(readFileSync(report, 'utf8')).toBe('');
  });

  it('leaves a missing report missing and a report untouched when the engine found no files', () => {
    const root = projectWith({});
    const report = path.join(root, 'checkstyle.xml');
    const engine = path.join(root, 'checkstyle-engine.xml');
    const own = '<?xml version="1.0"?>\n<checkstyle version="13.5.0">\n</checkstyle>\n';
    writeFileSync(engine, checkstyleXml('13.5.0', ''));
    mergeReports(report, engine);
    expect(existsSync(report)).toBe(false);
    writeFileSync(report, own);
    mergeReports(report, engine);
    expect(readFileSync(report, 'utf8')).toBe(own);
  });

  it('refuses a report without a checkstyle element', () => {
    expect(() => reportBody('<pmd/>')).toThrow('no <checkstyle> element');
  });
});

describe('readReportWithEngine', () => {
  const own =
    '<?xml version="1.0"?>\n<checkstyle version="13.5.0">\n<file name="/p/C.java">\n</file>\n</checkstyle>\n';

  function reportsWith(plan: boolean) {
    const root = projectWith({});
    const task = path.join(root, 'checkstyle-guards', 'checkstyleMain');
    mkdirSync(task, { recursive: true });
    writeFileSync(path.join(root, 'checkstyle.xml'), own);
    const engine = path.join(task, 'checkstyle-engine.xml');
    writeFileSync(engine, checkstyleXml('13.5.0', fileElements(['/p/A.java'], [ROW])));
    if (plan) {
      const report = path.join(root, 'checkstyle.xml');
      writeFileSync(
        path.join(task, 'merge-plan.json'),
        JSON.stringify({ report, engineReport: engine }),
      );
    }
    return root;
  }

  it('adds the engine files when the task left a merge plan, without touching the file', () => {
    const root = reportsWith(true);
    const merged = readReportWithEngine(root, 'checkstyle.xml');
    expect(ingestCheckstyle(merged, { root: '/' }).findings.map((finding) => finding.path)).toEqual(
      ['p/A.java'],
    );
    expect(readFileSync(path.join(root, 'checkstyle.xml'), 'utf8')).toBe(own);
    expect(readReportWithEngine(root, 'checkstyle.xml')).toBe(merged);
  });

  it('reads a report as it is without a merge plan or for another report', () => {
    expect(readReportWithEngine(reportsWith(false), 'checkstyle.xml')).toBe(own);
    const root = reportsWith(true);
    writeFileSync(path.join(root, 'checkstyle-test.xml'), own);
    expect(readReportWithEngine(root, 'checkstyle-test.xml')).toBe(own);
  });
});
