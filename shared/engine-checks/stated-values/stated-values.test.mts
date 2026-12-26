import { writeFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { SHARED_EXCEPTION_RULES } from '../../policy.mts';
import { STATED_RULE_IDS, statedRules } from '../../project-rules/families/stated-rules.mts';
import type { EngineHooks } from '../../engine/engine-run.mts';
import { statedValueFindings } from './stated-values.mts';

const ENVIRONMENT = { NITPICKER_ENGINE: process.execPath };

function answering(findings: readonly unknown[]): EngineHooks {
  return {
    run: (argumentList) => {
      const out = argumentList[argumentList.indexOf('--out') + 1] ?? '';
      const rows = argumentList[0] === 'stated-values' ? findings : [];
      writeFileSync(out, JSON.stringify({ findings: rows }));
      return { status: 0, stdout: '', stderr: '' };
    },
  };
}

const ROW = {
  file: 'src/a.ts',
  rule: 'repeated-format',
  line: 3,
  message: 'The regex `x` is also written in src/b.ts.',
  data: { subject: '/x/u' },
};

describe('stated value findings', () => {
  const request = {
    projectRoot: '.',
    files: ['src/a.ts', 'src/b.ts'],
    environment: ENVIRONMENT,
    analyzerName: 'structure',
    exceptions: [],
  };

  it('reports an engine row as a report-only finding', () => {
    expect(statedValueFindings(request, answering([ROW]))).toEqual([
      {
        tool: 'structure',
        rule: 'repeated-format',
        path: 'src/a.ts',
        identity: 'repeated-format:6b2c235e1fb1ed0d8cce73cb',
        message:
          'The regex `x` is also written in src/b.ts. If this is intended, add {"rule":"repeated-format","paths":["src/a.ts"],"reason":"..."} to "exceptions" in nitpicker.config.json.',
        classification: 'descriptive',
        location: { line: 3 },
      },
    ]);
  });

  it('asks the helper index about the TypeScript and JavaScript files', () => {
    const asked: string[] = [];
    const hooks: EngineHooks = {
      run: (argumentList) => {
        const out = argumentList[argumentList.indexOf('--out') + 1] ?? '';
        const language = argumentList[argumentList.indexOf('--language') + 1] ?? '';
        const copies = argumentList[0] === 'helpers';
        if (copies) {
          asked.push(language);
        }
        const row = { ...ROW, rule: 'helper-copy', file: `copy.${language}` };
        writeFileSync(out, JSON.stringify({ findings: copies ? [row] : [] }));
        return { status: 0, stdout: '', stderr: '' };
      },
    };
    const files = ['src/a.tsx', 'src/b.mjs', 'src/C.java', 'src/d.rs', 'src/E.kt'];
    const found = statedValueFindings({ ...request, files }, hooks);
    expect(asked).toEqual(['typescript']);
    expect(found.map((finding) => finding.path)).toEqual(['copy.typescript']);
  });

  it('fails on a repeated condition only', () => {
    const rows = Object.values(STATED_RULE_IDS).map((rule) => ({ ...ROW, rule }));
    const failing = statedValueFindings(request, answering(rows)).filter(
      ({ classification }) => classification === 'enforceable',
    );
    expect(failing.map(({ rule }) => rule)).toEqual([STATED_RULE_IDS.repeatedCondition]);
  });

  it('leaves out an excepted file', () => {
    const exceptions = [{ rule: 'repeated-format', paths: ['src/a.ts'], reason: 'kept apart' }];
    expect(statedValueFindings({ ...request, exceptions }, answering([ROW]))).toEqual([]);
  });

  it('accepts an exception entry and names the presets that run each rule', () => {
    const ids = Object.values(STATED_RULE_IDS);
    expect(ids.filter((rule) => !SHARED_EXCEPTION_RULES.includes(rule))).toEqual([]);
    const languages = statedRules(STATED_RULE_IDS).map(({ enforcedBy }) =>
      Object.entries(enforcedBy ?? {}).flatMap(([name, runs]) => (runs === true ? [name] : [])),
    );
    expect(languages).toEqual([
      ['typescript', 'javascript', 'java', 'rust'],
      ['typescript', 'java'],
      ['typescript', 'javascript', 'java', 'rust'],
      ['typescript', 'javascript'],
      ['typescript'],
      ['java', 'rust'],
      ['java'],
      ['typescript', 'javascript'],
      ['typescript', 'javascript', 'java'],
      ['java'],
      ['typescript', 'java'],
      ['typescript', 'javascript', 'java'],
    ]);
  });

  it('notes a file the engine could not read and a run that failed', () => {
    const unread: EngineHooks = {
      run: (argumentList) => {
        const out = argumentList[argumentList.indexOf('--out') + 1] ?? '';
        writeFileSync(out, JSON.stringify({ findings: [], handBacks: [{ file: 'src/a.ts' }] }));
        return { status: 0, stdout: '', stderr: '' };
      },
    };
    const failed: EngineHooks = { run: () => ({ status: 1, stdout: '', stderr: '' }) };
    expect(statedValueFindings(request, unread)).toEqual([]);
    expect(statedValueFindings(request, failed)).toEqual([]);
    expect(statedValueFindings({ ...request, environment: { NITPICKER_ENGINE: 'off' } })).toEqual(
      [],
    );
  });

  it('asks nothing without files', () => {
    expect(statedValueFindings({ ...request, files: [] })).toEqual([]);
  });
});
