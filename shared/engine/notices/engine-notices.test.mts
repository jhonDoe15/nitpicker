import { existsSync, mkdirSync, mkdtempSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import {
  clearEngineNotice,
  ENGINE_UNAVAILABLE_RULE,
  engineFailureFindings,
  engineNoticesUnder,
  engineReasonOf,
  engineRunNotes,
  NO_ENGINE_REASON,
  noticeFor,
  writeEngineNotice,
} from './engine-notices.mts';

const CPD = { step: 'cpd', tool: 'cpd', label: 'PMD CPD', unchecked: 'The copy-paste search' };
const PMD = { step: 'pmd', tool: 'pmd', label: 'PMD', unchecked: "nitpicker's PMD rules" };

function tempRoot(): string {
  return mkdtempSync(path.join(tmpdir(), 'nitpicker-engine-notices-'));
}

describe('engine notices', () => {
  it('writes one notice file per step and clears it again', () => {
    const root = tempRoot();
    writeEngineNotice(path.join(root, 'cpd'), noticeFor(CPD, NO_ENGINE_REASON));

    expect(engineNoticesUnder([root])).toEqual([
      { ...CPD, reason: NO_ENGINE_REASON, failed: false },
    ]);

    clearEngineNotice(path.join(root, 'cpd'), 'cpd');

    expect(existsSync(path.join(root, 'cpd', 'engine-notice-cpd.json'))).toBe(false);
    expect(engineNoticesUnder([root])).toEqual([]);
  });

  it('keeps one notice per step across modules, failed when any module failed', () => {
    const root = tempRoot();
    writeEngineNotice(path.join(root, 'a'), noticeFor(CPD, NO_ENGINE_REASON));
    writeEngineNotice(
      path.join(root, 'b'),
      noticeFor(CPD, engineReasonOf(new Error('boom')), true),
    );
    writeEngineNotice(path.join(root, 'b'), noticeFor(PMD, NO_ENGINE_REASON));

    const notices = engineNoticesUnder([root, root, path.join(root, 'missing')]);

    expect(notices.map(({ step, failed, reason }) => ({ step, failed, reason }))).toEqual([
      { step: 'cpd', failed: true, reason: 'the engine failed: boom' },
      { step: 'pmd', failed: false, reason: NO_ENGINE_REASON },
    ]);
  });

  it('keeps the advice of a notice', () => {
    const notice = { ...noticeFor(CPD, NO_ENGINE_REASON), advice: 'Install it.' };
    const root = tempRoot();
    writeEngineNotice(root, notice);

    expect(engineNoticesUnder([root])).toEqual([notice]);
  });

  it('skips notice files it cannot read', () => {
    const root = tempRoot();
    mkdirSync(root, { recursive: true });
    writeFileSync(path.join(root, 'engine-notice-broken.json'), '{');
    writeFileSync(path.join(root, 'engine-notice-empty.json'), '{}');

    expect(engineNoticesUnder([root])).toEqual([]);
  });

  it('turns an unavailable engine into a run note and a failed one into a tool error', () => {
    const off = noticeFor(PMD, NO_ENGINE_REASON);
    const failed = noticeFor(CPD, engineReasonOf(new Error('')), true);

    expect(engineRunNotes([off, failed])).toEqual([
      {
        tool: 'pmd',
        message:
          "nitpicker's PMD rules did not run: the engine is off (NITPICKER_ENGINE=off) or has no binary for this " +
          'platform. nitpicker does not start PMD in their place; install or fix the engine to check them.',
      },
    ]);
    expect(engineFailureFindings([off, failed])).toEqual([
      {
        tool: 'cpd',
        rule: ENGINE_UNAVAILABLE_RULE,
        path: '.',
        identity: 'engine-unavailable:cpd',
        message:
          'The copy-paste search did not run: the engine failed: no message. nitpicker does not start PMD CPD ' +
          'in their place; install or fix the engine to check them.',
        classification: 'tool-error',
      },
    ]);
  });
});
