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
      writeFileSync(out, JSON.stringify({ findings }));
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
          'The regex `x` is also written in src/b.ts. If this is intended, add ' +
          '{"rule":"repeated-format","paths":["src/a.ts"],"reason":"..."} ' +
          'to "exceptions" in nitpicker.config.json.',
        classification: 'descriptive',
        location: { line: 3 },
      },
    ]);
  });

  it('leaves out an excepted file', () => {
    const exceptions = [{ rule: 'repeated-format', paths: ['src/a.ts'], reason: 'kept apart' }];
    expect(statedValueFindings({ ...request, exceptions }, answering([ROW]))).toEqual([]);
  });

  it('accepts an exception entry and names the presets that run each rule', () => {
    const accepted = new Set<string>(SHARED_EXCEPTION_RULES);
    expect(['repeated-format', 'restated-list'].filter((rule) => !accepted.has(rule))).toEqual([]);
    const columns = statedRules(STATED_RULE_IDS).map((rule) => rule.enforcedBy);
    const none = { kotlin: false, python: false, go: false };
    const withRust = { ...none, typescript: true, javascript: true, java: true, rust: true };
    expect(columns).toEqual([
      withRust,
      { ...none, typescript: true, javascript: false, java: true, rust: false },
      withRust,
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
