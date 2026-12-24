import { writeFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { SHARED_EXCEPTION_RULES } from '../../policy.mts';
import { STATED_RULE_IDS, statedRules } from '../../project-rules/families/stated-rules.mts';
import type { EngineHooks } from '../engine-run.mts';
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
    expect(statedValueFindings(request, answering([ROW]))).toMatchObject([
      {
        tool: 'structure',
        rule: 'repeated-format',
        path: 'src/a.ts',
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

  it('leaves out an excepted file', () => {
    const exceptions = [{ rule: 'repeated-format', paths: ['src/a.ts'], reason: 'kept apart' }];
    expect(statedValueFindings({ ...request, exceptions }, answering([ROW]))).toEqual([]);
  });

  it('accepts an exception entry and names the presets that run each rule', () => {
    expect(SHARED_EXCEPTION_RULES).toEqual(
      expect.arrayContaining(['repeated-format', 'restated-list']),
    );
    const columns = statedRules(STATED_RULE_IDS).map((rule) => rule.enforcedBy);
    expect(columns).toMatchObject([
      { typescript: true, kotlin: false, rust: true },
      { javascript: false, java: true, python: false },
      { javascript: true, kotlin: false, rust: true },
      { typescript: true, java: false, rust: false },
      { typescript: true, javascript: false, java: false },
      { typescript: false, javascript: false, java: true },
      { typescript: false, javascript: false, java: true },
      { typescript: true, javascript: true, java: false },
      { typescript: false, java: true, rust: false },
      { typescript: true, javascript: true, java: true, kotlin: false, rust: false },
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
