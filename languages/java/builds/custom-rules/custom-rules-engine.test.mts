import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import {
  CUSTOM_RULES_REPORT,
  CUSTOM_RULES_RUN,
  customRulesOnEngine,
  JAVA_CUSTOM_RULES_VARIABLE,
} from './custom-rules-engine.mts';

const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-java-custom-engine-'));
const rulesFile = path.join(root, 'rules.json');
const RULE = { file: 'r/a.yaml', id: 'no-a', language: 'java', severity: 'error', labels: [] };
writeFileSync(
  rulesFile,
  JSON.stringify({ root: '/project', sources: ['/project/.nitpicker/rules'], rules: [RULE] }),
);

const emptyRulesFile = path.join(root, 'no-rules.json');
writeFileSync(emptyRulesFile, JSON.stringify({ root: '/project', sources: [], rules: [] }));

afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

function reportDir(): string {
  return mkdtempSync(path.join(root, 'report-'));
}

function planOf(directory: string, sources: readonly string[] = ['/project/src/main/java']) {
  return { reportDir: directory, sources, auxClasspath: '/aux.txt', javaHome: '/jdk' };
}

const ENVIRONMENT = { NITPICKER_ENGINE: process.execPath, [JAVA_CUSTOM_RULES_VARIABLE]: rulesFile };

describe('the java custom rules in the lint step', () => {
  it('runs the engine from the project root on the module sources with its classpath and the rule files', () => {
    const directory = reportDir();
    const calls: (readonly string[])[] = [];
    const folders: (string | undefined)[] = [];
    customRulesOnEngine(planOf(directory), ENVIRONMENT, (argumentList, { cwd }) => {
      calls.push(argumentList);
      folders.push(cwd);
      return { status: 0, stdout: '', stderr: '' };
    });

    expect(folders).toEqual(['/project']);
    expect(calls).toEqual([
      [
        '/project/src/main/java',
        '--custom-rules',
        '/project/.nitpicker/rules',
        '--rules',
        'custom/no-a',
        '--classpath',
        '/aux.txt',
        '--jdk',
        '/jdk',
        '--out',
        path.join(directory, CUSTOM_RULES_REPORT),
      ],
    ]);
    expect(JSON.parse(readFileSync(path.join(directory, CUSTOM_RULES_RUN), 'utf8'))).toEqual({
      rules: [{ ...RULE, types: false }],
    });
  });

  it('records why the engine failed', () => {
    const directory = reportDir();
    customRulesOnEngine(planOf(directory), ENVIRONMENT, () => ({
      status: 2,
      stdout: '',
      stderr: 'bad classpath\n',
    }));

    expect(JSON.parse(readFileSync(path.join(directory, CUSTOM_RULES_RUN), 'utf8'))).toEqual({
      rules: [{ ...RULE, types: false }],
      failure: 'bad classpath',
    });
  });

  it('names the exit status when the engine fails without a message', () => {
    const directory = reportDir();
    customRulesOnEngine(planOf(directory), ENVIRONMENT, () => ({
      status: 3,
      stdout: '',
      stderr: ' \n',
    }));

    expect(JSON.parse(readFileSync(path.join(directory, CUSTOM_RULES_RUN), 'utf8'))).toEqual({
      rules: [{ ...RULE, types: false }],
      failure: 'exit status 3',
    });
  });

  it.each([
    ['no rules are handed over', { NITPICKER_ENGINE: process.execPath }, undefined],
    ['the engine is off', { ...ENVIRONMENT, NITPICKER_ENGINE: 'off' }, undefined],
    ['the module has no sources', ENVIRONMENT, []],
    [
      'the rules file lists no rule',
      { ...ENVIRONMENT, [JAVA_CUSTOM_RULES_VARIABLE]: emptyRulesFile },
      undefined,
    ],
  ])('runs nothing and clears an old run when %s', (_, environment, sources) => {
    const directory = reportDir();
    writeFileSync(path.join(directory, CUSTOM_RULES_RUN), '{}');
    customRulesOnEngine(planOf(directory, sources), environment, () => {
      throw new Error('the engine ran');
    });

    expect(existsSync(path.join(directory, CUSTOM_RULES_RUN))).toBe(false);
  });
});
