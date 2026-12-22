import { existsSync, mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, beforeAll, describe, expect, it, vi } from 'vitest';
import { findEngine } from '../../../../../shared/engine/engine-binary.mts';
import {
  analyzedRun,
  gradleModulesProject,
  type ParityRun,
} from '../session/test-support/parity-project.mts';

const BUILD_TIMEOUT_MS = 300_000;
const enabled = process.env['NITPICKER_JAVA_E2E'] === '1';
const gradle = process.env['NITPICKER_GRADLE'] ?? 'gradle';
const MODULES = [
  ['guards-project', 'guards'],
  ['effects-project', 'effects'],
  ['guards-project', 'guards-again'],
] as const;
const engineOn = findEngine(process.env) !== undefined;
const SERVED_SCRIPTS = engineOn
  ? ['write-rules', 'gradle-guards', 'host-job']
  : ['write-rules', 'tool-commands', 'gradle-guards', 'host-job'];
const SERVED = /^served (?<script>[\w-]+)\.m[jt]s \w+ on \d+$/u;
const base = mkdtempSync(path.join(tmpdir(), 'nitpicker-node-calls-'));
const trace = path.join(base, 'trace.log');

afterAll(() => {
  rmSync(base, { recursive: true, force: true });
});

function analyze(root: string, served: boolean): ParityRun {
  vi.stubEnv('NITPICKER_NODE_CALLS_OFF', served ? undefined : '1');
  vi.stubEnv('NITPICKER_NODE_CALLS_TRACE', served ? trace : undefined);
  try {
    return analyzedRun(root, { gradle, preset: 'java' });
  } finally {
    vi.unstubAllEnvs();
  }
}

function traceLines(): string[] {
  return existsSync(trace) ? readFileSync(trace, 'utf8').split('\n').filter(Boolean) : [];
}

describe.skipIf(!enabled)(
  'the Node helper calls of a Gradle build with three Java projects',
  () => {
    let root: string;
    let own: ParityRun;
    let served: ParityRun;

    beforeAll(() => {
      root = gradleModulesProject(path.join(base, 'java'), 'calls', MODULES);
      own = analyze(root, false);
    }, BUILD_TIMEOUT_MS);

    beforeAll(() => {
      served = analyze(root, true);
    }, BUILD_TIMEOUT_MS);

    it('write the reports of a process per call from a few long-lived processes', () => {
      const lines = traceLines();
      const scripts = new Set(lines.map((line) => SERVED.exec(line)?.groups?.['script']));
      const started = lines.filter((line) => line.startsWith('started ')).length;
      const calls = lines.filter((line) => SERVED.test(line)).length;

      expect(served.reports).toEqual(own.reports);
      expect(served.findings).toEqual(own.findings);
      expect(SERVED_SCRIPTS.filter((script) => !scripts.has(script))).toEqual([]);
      expect(started).toBeGreaterThan(0);
      expect(started * 2).toBeLessThan(calls);
    });
  },
);
