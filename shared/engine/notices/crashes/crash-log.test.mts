import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { troubleshootingSentence } from '../../../messages/troubleshooting.mts';
import { findEngine } from '../../engine-binary.mts';
import { runEngineSync } from '../../engine-run.mts';
import { engineCrashedOn, openCrashLog, withoutEngineLog } from './crash-log.mts';
import { noteEngineFailure, noteMissingEngine } from '../notice-scope.mts';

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
      return { run, findings: log.read('rust', folder).findings };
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

describe('an engine step noted outside a notice scope in an analyzer process', () => {
  afterEach(() => {
    vi.unstubAllEnvs();
  });

  const step = (name: string) => ({
    step: name,
    tool: 'structure',
    label: 'the Rust analyzer',
    unchecked: `The ${name} checks`,
  });

  it('is a tool error when it failed and a run note when it did not run', () => {
    const log = openCrashLog();
    const warn = vi.spyOn(process, 'emitWarning').mockImplementation(() => undefined);
    vi.stubEnv('NITPICKER_ENGINE_CRASHES', log.environment['NITPICKER_ENGINE_CRASHES']);

    noteMissingEngine(step('size'));
    noteEngineFailure(step('size'), 'the engine failed: x');
    noteMissingEngine(step('size'));
    noteMissingEngine(step('copy'));
    const { findings, runNotes } = log.read('rust', '/project');
    log.remove();

    expect(findings.map(({ tool, rule, identity }) => [tool, rule, identity])).toEqual([
      ['structure', 'engine-unavailable', 'engine-unavailable:size'],
    ]);
    expect(runNotes.map(({ tool, message }) => [tool, message.split(' did not run')[0]])).toEqual([
      ['structure', 'The copy checks'],
    ]);
    expect(warn).not.toHaveBeenCalled();
    warn.mockRestore();
  });
});

describe("an engine's log that cannot be written", () => {
  afterEach(() => {
    vi.unstubAllEnvs();
  });

  it('leaves the warning, and says why', () => {
    const warn = vi.spyOn(process, 'emitWarning').mockImplementation(() => undefined);
    vi.stubEnv('NITPICKER_ENGINE_CRASHES', '/no-such-folder/log');

    noteEngineFailure(
      { step: 'unwritable', tool: 'structure', label: 'the engine', unchecked: 'The checks' },
      'the engine failed: x',
    );

    expect(warn.mock.calls.map(([warning]) => String(warning).split(':')[0])).toEqual([
      'nitpicker could not write its engine log',
      'The checks did not run',
    ]);
    warn.mockRestore();
  });
});

describe('the environment of a process that runs the code of the project', () => {
  it('has no engine log and keeps the rest', () => {
    expect(withoutEngineLog({ NITPICKER_ENGINE_CRASHES: '/log', PATH: '/bin' })).toEqual({
      PATH: '/bin',
    });
  });
});
