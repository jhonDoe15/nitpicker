import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { troubleshootingSentence } from '../../../messages/troubleshooting.mts';
import { findEngine } from '../../engine-binary.mts';
import { runEngineSync } from '../../engine-run.mts';
import { engineCrashedOn, openCrashLog, withoutEngineLog } from './crash-log.mts';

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

describe('a file the engine handed back', () => {
  afterEach(() => {
    vi.unstubAllEnvs();
  });

  it('is known to have crashed when the log names it, by its full or its shown path', () => {
    const log = openCrashLog();
    const file = String(log.environment['NITPICKER_ENGINE_CRASHES']);
    writeFileSync(file, `${JSON.stringify({ file: '/project/src/a.rs' })}\n`);
    vi.stubEnv('NITPICKER_ENGINE_CRASHES', file);

    const known = ['src/a.rs', '/project/src/a.rs', 'b.rs', 'rc/a.rs'].map(engineCrashedOn);
    log.remove();
    vi.stubEnv('NITPICKER_ENGINE_CRASHES', undefined);

    expect(known).toEqual([true, true, false, false]);
    expect(engineCrashedOn('src/a.rs')).toBe(false);
  });
});

describe('the environment of a process that runs the code of the project', () => {
  it('has no engine log and keeps the rest', () => {
    expect(withoutEngineLog({ NITPICKER_ENGINE_CRASHES: '/log', PATH: '/bin' })).toEqual({
      PATH: '/bin',
    });
  });
});
