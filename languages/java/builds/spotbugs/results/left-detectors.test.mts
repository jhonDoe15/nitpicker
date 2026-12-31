import { mkdtempSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { detectorsLeft } from '../detectors/spotbugs-plan.mts';
import { ON_ENGINE } from '../spotbugs-patterns.mts';
import { leftDetectorNotes } from './left-detectors.mts';
import { SPOTBUGS_ENGINE_SARIF } from './spotbugs-engine-notice.mts';

function reportRoot({ onEngine }: { readonly onEngine: boolean }): string {
  const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-left-detectors-'));
  if (onEngine) {
    writeFileSync(path.join(root, SPOTBUGS_ENGINE_SARIF), '{}');
  }
  return root;
}

describe('leftDetectorNotes', () => {
  it('says once how many detectors did not run when the engine ran in place of SpotBugs', () => {
    const roots = [reportRoot({ onEngine: true }), reportRoot({ onEngine: true })];

    const notes = leftDetectorNotes(roots, {});

    expect(notes).toHaveLength(1);
    expect(notes[0]?.tool).toBe('spotbugs');
    expect(notes[0]?.message).toContain(
      `${String(detectorsLeft(ON_ENGINE, {}).length)} SpotBugs detectors`,
    );
    expect(notes[0]?.message).toContain('NITPICKER_SPOTBUGS_JVM=1');
  });

  it('says nothing when no module ran its SpotBugs patterns on the engine', () => {
    expect(leftDetectorNotes([reportRoot({ onEngine: false })], {})).toStrictEqual([]);
  });

  it('says nothing when SpotBugs runs the detectors itself', () => {
    expect(
      leftDetectorNotes([reportRoot({ onEngine: true })], { NITPICKER_SPOTBUGS_JVM: '1' }),
    ).toStrictEqual([]);
  });

  it('says nothing when every enabled detector is on the engine', () => {
    expect(
      leftDetectorNotes([reportRoot({ onEngine: true })], {
        NITPICKER_SPOTBUGS_DETECTORS: 'ConstructorThrow',
      }),
    ).toStrictEqual([]);
  });
});
