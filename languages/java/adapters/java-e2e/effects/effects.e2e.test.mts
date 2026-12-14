import { cpSync, existsSync, mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { collectJavaFindings } from '../../java-diff.mts';
import {
  JAVA_EFFECTS,
  JAVA_EFFECTS_FIXTURE,
  JAVA_LOOP_LINES,
} from '../../effects/test-support/effects-projects.mts';
import { effectsSummary, loopLines } from '../test-support/views/effects-views.mts';
import { fieldOf, listOf, parseJson, textOf } from '../../../../../shared/values/readers.mts';
import type { JavaFinding } from '../../typed/java-values.mts';
import { findEngine } from '../../../../../shared/engine/engine-binary.mts';

const enabled = process.env['NITPICKER_JAVA_E2E'] === '1';
// The e2e jobs carry no engine binary; the rules are then only checked to report themselves as not run.
const engineOn = findEngine(process.env) !== undefined;
const gradle = process.env['NITPICKER_GRADLE'] ?? 'gradle';

function runIn(work: string, environment: Readonly<Record<string, string | undefined>>) {
  const projectRoot = path.join(work, 'shop');
  cpSync(JAVA_EFFECTS_FIXTURE, projectRoot, { recursive: true });
  const warnings: string[] = [];
  const findings = collectJavaFindings(projectRoot, {
    gradle,
    policy: {},
    environment,
    warn: { write: (text: string) => warnings.push(text) },
    reportDirectory: path.join(work, 'reports'),
  });
  return { findings, warnings };
}

function reportIn(work: string): unknown {
  return parseJson(readFileSync(path.join(work, 'reports', 'root', 'effects.json'), 'utf8'));
}

describe.skipIf(!enabled)('the effects rules on a Gradle Java project', () => {
  let work: string;
  let off: string;
  let findings: readonly JavaFinding[];
  let warnings: readonly string[];

  beforeAll(() => {
    work = mkdtempSync(path.join(tmpdir(), 'nitpicker-effects-'));
    ({ findings, warnings } = runIn(work, { ...process.env }));
  }, 300_000);

  beforeAll(() => {
    off = mkdtempSync(path.join(tmpdir(), 'nitpicker-effects-off-'));
    runIn(off, { ...process.env, NITPICKER_ENGINE: 'off' });
  }, 300_000);

  afterAll(() => {
    rmSync(work, { recursive: true, force: true });
    rmSync(off, { recursive: true, force: true });
  });

  it.skipIf(!engineOn)(
    'runs the rules on the engine once for the build and leaves no engine request behind',
    () => {
      expect(warnings.filter((text) => text.includes('effects'))).toEqual([]);
      expect(existsSync(path.join(work, 'reports', 'root', 'effects-engine.json'))).toBe(false);
    },
  );

  it('reports the rules as not run, in one notice and with no Java fallback, with the engine off', () => {
    expect(reportIn(off)).toEqual({
      unavailable:
        'The effects rules did not run: they run on the nitpicker engine, and it is off (NITPICKER_ENGINE=off) or has no binary for this platform',
    });
    expect(existsSync(path.join(off, 'reports', 'root', 'effects-engine.json'))).toBe(false);
  });

  it.skipIf(!engineOn)(
    'reports helper calls per item and accumulator copies, and leaves the allowed forms alone',
    () => {
      const report = reportIn(work);

      expect(effectsSummary({ violations: listOf(fieldOf(report, 'violations')) })).toEqual(
        JAVA_EFFECTS,
      );
    },
  );

  it.skipIf(!engineOn)(
    'keeps one finding per line where PMD reports the direct call, and names the exception route',
    () => {
      const { loops, allowed } = JAVA_LOOP_LINES;
      const effects = findings.filter((finding) => finding.tool === 'effects');

      expect(loopLines(findings, 'pmd', loops)).toEqual(JAVA_LOOP_LINES.pmd);
      expect(loopLines(findings, 'effects', loops)).toEqual(JAVA_LOOP_LINES.effects);
      expect(loopLines(findings, 'pmd', allowed)).toEqual([]);
      expect(
        effects.every((finding) => textOf(finding.message).includes(`"effects/${finding.rule}"`)),
      ).toBe(true);
    },
  );
});
