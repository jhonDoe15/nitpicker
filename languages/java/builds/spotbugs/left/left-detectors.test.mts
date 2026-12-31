import { mkdtempSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { detectorsLeft } from '../detectors/spotbugs-plan.mts';
import { ON_ENGINE } from '../spotbugs-patterns.mts';
import { leftDetectorNotes } from './left-detectors.mts';
import {
  SPOTBUGS_ENGINE_LEFT_OUT,
  SPOTBUGS_ENGINE_SARIF,
} from '../results/spotbugs-engine-notice.mts';

function reportRoot({ onEngine }: { readonly onEngine: boolean }): string {
  const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-left-detectors-'));
  if (onEngine) {
    writeFileSync(path.join(root, SPOTBUGS_ENGINE_SARIF), '{}');
  }
  return root;
}

const COUNT = String(detectorsLeft(ON_ENGINE, {}).length);
const FIRST = `SpotBugs detectors missing from this run: ${COUNT}. The engine does not have them in full yet, and SpotBugs itself no longer starts. `;
const LAST = 'Set NITPICKER_SPOTBUGS_JVM=1 to run them.';

describe('leftDetectorNotes', () => {
  it('says once how many detectors did not run when the engine ran in place of SpotBugs', () => {
    const roots = [reportRoot({ onEngine: true }), reportRoot({ onEngine: true })];

    const notes = leftDetectorNotes(roots, {});

    expect(notes).toStrictEqual([{ tool: 'spotbugs', message: `${FIRST}${LAST}` }]);
  });

  it('says how many more patterns the engine leaves out of modules with Lombok', () => {
    const roots = ['0', '64', '33'].map((count) => {
      const root = reportRoot({ onEngine: true });
      writeFileSync(path.join(root, SPOTBUGS_ENGINE_LEFT_OUT), count);
      return root;
    });

    expect(leftDetectorNotes(roots, {})).toStrictEqual([
      {
        tool: 'spotbugs',
        message: `${FIRST}In modules that use Lombok up to 64 more patterns did not run, because the engine does not see all the code Lombok writes. ${LAST}`,
      },
    ]);
    expect(leftDetectorNotes(roots.slice(0, 1), {})).toStrictEqual([
      { tool: 'spotbugs', message: `${FIRST}${LAST}` },
    ]);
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
