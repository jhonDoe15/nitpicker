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

describe.skipIf(!enabled).each(builds)(
  'a %s module whose sources reach a linked folder',
  (build) => {
    const workspace = mkdtempSync(path.join(tmpdir(), 'nitpicker-cpd-inputs-'));
    const off: { run?: CpdRun } = {};

    afterAll(() => {
      rmSync(workspace, { recursive: true, force: true });
    });

    it('finds the clones with PMD CPD when the engine is off', (context) => {
      context.skip(!engineAvailable, NO_ENGINE);
      off.run = runCpd(build, commands[build], workspace, {
        ...process.env,
        NITPICKER_ENGINE: 'off',
      });

      expect(off.run.rows).not.toEqual([]);
      expect(off.run.logs).toEqual([]);
    }, 180_000);

    it('finds the same clones on the engine, without starting PMD CPD', (context) => {
      context.skip(!engineAvailable, NO_ENGINE);
      const on = runCpd(build, commands[build], workspace, process.env);

      expect(on.logs).toEqual(['the engine wrote this report\n']);
      expect(on.rows).toEqual(off.run?.rows);
    }, 180_000);
  },
);
