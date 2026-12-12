import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import {
  CUSTOM_RULES_REPORT,
  CUSTOM_RULES_RUN,
  JAVA_CUSTOM_RULES_VARIABLE,
} from '../../builds/custom-rules/custom-rules-engine.mts';
import { CUSTOM_RULES_FAILED_RULE, readCustomRuleFindings } from './custom-rule-findings.mts';
import { withJavaCustomRules } from './java-custom-rules.mts';

const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-java-custom-findings-'));
const project = path.join(root, 'project');
const reports = path.join(root, 'reports');
mkdirSync(path.join(project, 'src'), { recursive: true });
mkdirSync(reports);
writeFileSync(path.join(project, 'src/A.java'), 'class A {\n  void a() { run(); } // later\n}\n');

afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

const ENGINE_REPORT = {
  schemaVersion: 1,
  engine: { name: 'nitpicker-engine', version: '0' },
  command: 'java',
};

const RULE = { file: 'r/a.yaml', id: 'no-run', language: 'java', severity: 'warning', labels: [] };

function ran(run: unknown, report?: unknown): void {
  writeFileSync(path.join(reports, CUSTOM_RULES_RUN), JSON.stringify(run));
  if (report !== undefined) {
    writeFileSync(path.join(reports, CUSTOM_RULES_REPORT), JSON.stringify(report));
  }
}

function read() {
  return readCustomRuleFindings({ reportRoot: reports, projectRoot: project, roots: [project] });
}

describe('the java custom rule findings of a module', () => {
  it('turns the rows into project findings and drops rows outside the project', () => {
    const row = {
      rule: 'custom/no-run',
      line: 2,
      column: 14,
      endLine: 2,
      endColumn: 19,
      message: 'm',
    };
    ran(
      { rules: [RULE] },
      {
        ...ENGINE_REPORT,
        findings: [
          { ...row, file: path.join(project, 'src/A.java') },
          { ...row, file: path.join(root, 'elsewhere/B.java') },
        ],
        handBacks: [],
      },
    );

    const findings = read();

    expect(findings.map(({ identity: _identity, ...finding }) => finding)).toEqual([
      {
        tool: 'custom-rules',
        rule: 'custom/no-run',
        path: 'src/A.java',
        message: 'm',
        classification: 'descriptive',
        location: { line: 2, column: 14, endLine: 2 },
      },
    ]);
    expect(findings[0]?.identity).toMatch(/^code:[\da-f]+$/u);
  });

  it('notes a file the grammar could not read', () => {
    const unread = { file: path.join(project, 'src/A.java'), rules: ['*'], reason: 'unparsed' };
    ran({ rules: [RULE] }, { ...ENGINE_REPORT, findings: [], handBacks: [unread] });

    expect(read().map(({ rule, path: file }) => [rule, file])).toEqual([
      ['custom-rules/file-not-read', 'src/A.java'],
    ]);
  });

  it('reports a report it cannot read as a tool error', () => {
    ran({ rules: [RULE] });
    writeFileSync(path.join(reports, CUSTOM_RULES_REPORT), '{"findings": [');

    expect(
      read().map(({ rule, classification, message }) => [
        rule,
        classification,
        message.includes('unreadable Java report: '),
      ]),
    ).toEqual([[CUSTOM_RULES_FAILED_RULE, 'tool-error', true]]);
  });

  it('reports a failed engine run as a tool error', () => {
    ran({ rules: [RULE], failure: 'bad classpath' });

    expect(read().map(({ rule, classification }) => [rule, classification])).toEqual([
      [CUSTOM_RULES_FAILED_RULE, 'tool-error'],
    ]);
  });

  it('reads nothing from a module whose lint step ran no custom rules', () => {
    rmSync(path.join(reports, CUSTOM_RULES_RUN));

    expect(read()).toEqual([]);
  });
});

describe('handing the java rules to the build', () => {
  const stub = path.join(root, 'engine.mjs');
  writeFileSync(
    stub,
    `#!${process.execPath}\nprocess.stdout.write(${JSON.stringify(
      `${JSON.stringify([RULE, { ...RULE, id: 'ts', language: 'typescript' }])}\n`,
    )});\n`,
    { mode: 0o755 },
  );
  const environment = { NITPICKER_ENGINE: stub };
  const handed = (customRules: unknown) =>
    withJavaCustomRules(
      { headPolicy: { customRules }, projectRoot: project, rulesRoot: project, environment },
      (given): unknown => {
        const listed = given[JAVA_CUSTOM_RULES_VARIABLE];
        return listed === undefined ? undefined : JSON.parse(readFileSync(listed, 'utf8'));
      },
    );

  it('lists the java rules and the rule files when the policy gives them to the Java analyzer', () => {
    expect(handed({ sources: ['.nitpicker/rules'], javaAnalyzer: true })).toEqual({
      root: project,
      sources: [path.join(project, '.nitpicker/rules')],
      rules: [{ ...RULE, types: false }],
    });
  });

  it('hands nothing over when the custom-rules analyzer runs the java rules', () => {
    expect(handed({ sources: ['.nitpicker/rules'] })).toBeUndefined();
  });

  it('hands nothing over when the rule files hold no java rule', () => {
    const typescriptOnly = path.join(root, 'typescript-engine.mjs');
    writeFileSync(
      typescriptOnly,
      `#!${process.execPath}\nprocess.stdout.write(${JSON.stringify(
        `${JSON.stringify([{ ...RULE, id: 'ts', language: 'typescript' }])}\n`,
      )});\n`,
      { mode: 0o755 },
    );
    const customRules = { sources: ['.nitpicker/rules'], javaAnalyzer: true };

    expect(
      withJavaCustomRules(
        {
          headPolicy: { customRules },
          projectRoot: project,
          rulesRoot: project,
          environment: { NITPICKER_ENGINE: typescriptOnly },
        },
        (given) => given[JAVA_CUSTOM_RULES_VARIABLE],
      ),
    ).toBeUndefined();
  });
});
