import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { findEngine } from '../../../../../../../shared/engine/engine-binary.mts';
import { runCpd, type Build, type CpdRun } from '../../../test-support/pmd/cpd-engine-inputs.mts';

const enabled = process.env['NITPICKER_JAVA_E2E'] === '1';
const engineAvailable = findEngine(process.env) !== undefined;
const NO_ENGINE = 'the engine binary is what looks for duplicates, so there is nothing to compare';
const builds: readonly Build[] = ['gradle', 'maven'];
const commands: Readonly<Record<Build, string>> = {
  gradle: process.env['NITPICKER_GRADLE'] ?? 'gradle',
  maven: process.env['NITPICKER_MAVEN'] ?? 'mvn',
};

const CLONE =
  'duplicate-clone Left.java {"line":3} This code repeats src/main/java/demo/more/Right.java:3 (14 lines).';
const NO_ENGINE_LOG =
  'not checked: the engine is off (NITPICKER_ENGINE=off) or has no binary for this platform\n';

describe.skipIf(!enabled).each(builds)(
  'a %s module whose sources reach a linked folder',
  (build) => {
    const workspace = mkdtempSync(path.join(tmpdir(), 'nitpicker-cpd-inputs-'));

    afterAll(() => {
      rmSync(workspace, { recursive: true, force: true });
    });

    it('finds the clones on the engine, without starting PMD CPD', (context) => {
      context.skip(!engineAvailable, NO_ENGINE);
      const on = runCpd(build, commands[build], workspace, process.env);

      expect(on.logs).toEqual(['the engine wrote this report\n']);
      expect(on.rows.map((row) => row.slice(0, CLONE.length))).toEqual([CLONE]);
      expect(on.notices).toEqual([]);
    }, 180_000);

    it('starts no PMD CPD when the engine is off, with one notice per step the engine would run', () => {
      const off = runCpd(build, commands[build], workspace, {
        ...process.env,
        NITPICKER_ENGINE: 'off',
      });

      expect(off.rows).toEqual([]);
      expect(off.logs).toEqual([NO_ENGINE_LOG]);
      expect(off.notices).toEqual(
        ['checkstyle', 'cpd', 'pmd', 'spotbugs', 'structure'].map(
          (step) => `engine-notice-${step}.json`,
        ),
      );
    }, 180_000);
  },
);
