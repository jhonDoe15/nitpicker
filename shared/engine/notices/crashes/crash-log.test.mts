import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { troubleshootingSentence } from '../../../messages/troubleshooting.mts';
import { findEngine } from '../../engine-binary.mts';
import { runEngineSync } from '../../engine-run.mts';
import { openCrashLog } from './crash-log.mts';

const HELP = String(troubleshootingSentence('a-rule-crashes'));
const binary = findEngine({});

describe.skipIf(binary === undefined)('a file the engine panics on', () => {
  let folder: string;

  beforeEach(() => {
    folder = mkdtempSync(path.join(tmpdir(), 'crash-log-'));
    mkdirSync(path.join(folder, 'src'));
    writeFileSync(path.join(folder, 'src/boom.rs'), 'pub fn a() {}\n');
    writeFileSync(path.join(folder, 'src/fine.rs'), 'pub fn b() {}\n');
  });

  afterEach(() => {
    rmSync(folder, { recursive: true, force: true });
  });

  function reused(flags: readonly string[]) {
    const log = openCrashLog();
    try {
      const run = runEngineSync(['rust-reuse', 'src', ...flags], {
        binary,
        cwd: folder,
        environment: { ...process.env, ...log.environment },
      });
      return { run, findings: log.findings('rust', folder) };
    } finally {
      log.remove();
    }
  }

  it('is a tool error that names it, and the other files are still answered', () => {
    const { run, findings } = reused(['--debug', 'test-panic=boom']);

    expect(run.stdout.trim().split('\n')).toHaveLength(2);
    expect(findings).toEqual([
      {
        tool: 'rust',
        rule: 'rule-crashed',
        path: 'src/boom.rs',
        identity: 'rule-crashed:engine',
        message:
          'The engine crashed on `src/boom.rs` in `rust-reuse` ' +
          '(the engine failed: test panic on src/boom.rs), so checks that read this file may be ' +
          'missing from this report. This is a bug in nitpicker, not in your code: ' +
          `please report it. ${HELP}`,
        classification: 'tool-error',
      },
    ]);
  });

  it('is not reported when nothing crashes', () => {
    expect(reused([]).findings).toEqual([]);
  });
});
