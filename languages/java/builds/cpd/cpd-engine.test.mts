import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../../shared/test-support/temp-projects.mts';
import type { EngineStart } from '../../../../shared/engine/engine-run.mts';
import { NO_ENGINE_REASON } from '../../../../shared/engine/notices/engine-notices.mts';
import { CPD_ENGINE_LOG, cpdOnEngine, cpdPlanOf, environmentOf } from './cpd-engine.mts';

const projectWith = useTempProjects('nitpicker-cpd-engine-');

const CPD_NOTICE = {
  step: 'cpd',
  tool: 'cpd',
  label: 'PMD CPD',
  unchecked: 'The copy-paste search',
};

function noticeOf(report: string): unknown {
  const file = path.join(path.dirname(report), 'engine-notice-cpd.json');
  return existsSync(file) ? JSON.parse(readFileSync(file, 'utf8')) : undefined;
}

function setup() {
  const root = projectWith({});
  const binary = path.join(root, 'nitpicker-engine');
  writeFileSync(binary, '');
  const report = path.join(root, 'cpd.xml');
  writeFileSync(report, 'stale');
  return {
    plan: { report, directories: [path.join(root, 'src')] },
    environment: { NITPICKER_ENGINE: binary },
    log: path.join(root, CPD_ENGINE_LOG),
  };
}

const writing: EngineStart = (argumentList) => {
  writeFileSync(String(argumentList[2]), '<pmd-cpd/>');
  return { status: 0, stdout: '', stderr: '' };
};

describe('cpdOnEngine', () => {
  it('lets the engine write cpd.xml and notes that it did', () => {
    const { plan, environment, log } = setup();
    const calls: (readonly string[])[] = [];
    const run: EngineStart = (argumentList, options) => {
      calls.push(argumentList);
      return writing(argumentList, options);
    };
    expect(cpdOnEngine(plan, environment, { run })).toBe(true);
    expect(calls).toEqual([['cpd', '--report', plan.report, ...plan.directories]]);
    expect(readFileSync(plan.report, 'utf8')).toBe('<pmd-cpd/>');
    expect(readFileSync(log, 'utf8')).toBe('the engine wrote this report\n');
  });

  it('leaves the module to CPD when the engine declines it', () => {
    const { plan, environment, log } = setup();
    const written: string[] = [];
    const run: EngineStart = () => ({ status: 3, stdout: '', stderr: 'symbolic link a\n' });
    const accepted = cpdOnEngine(plan, environment, {
      run,
      log: { write: (text) => written.push(text) },
    });
    expect(accepted).toBe(false);
    expect(existsSync(plan.report)).toBe(false);
    expect(readFileSync(log, 'utf8')).toBe('CPD runs: symbolic link a\n');
    expect(written).toEqual([
      'nitpicker: the engine did not look for duplicates, PMD CPD does: symbolic link a\n',
    ]);
  });

  it('writes an empty report and a notice, and runs no CPD, when the engine is switched off', () => {
    const { plan } = setup();
    const run: EngineStart = () => {
      throw new Error('not called');
    };
    expect(cpdOnEngine(plan, { NITPICKER_ENGINE: 'off' }, { run })).toBe(true);
    expect(readFileSync(plan.report, 'utf8')).toBe(
      [
        '<?xml version="1.0" encoding="UTF-8" standalone="no"?>',
        '<pmd-cpd xmlns="https://pmd-code.org/schema/cpd-report" version="1.0.0">',
        '</pmd-cpd>',
        '',
      ].join('\n'),
    );
    expect(noticeOf(plan.report)).toEqual({
      ...CPD_NOTICE,
      reason: NO_ENGINE_REASON,
      failed: false,
    });
  });

  it('writes a failure notice, and runs no CPD, when the engine breaks', () => {
    const { plan, environment } = setup();
    const run: EngineStart = () => ({ status: 101, stdout: '', stderr: 'panicked\n' });
    expect(cpdOnEngine(plan, environment, { run, log: { write: () => true } })).toBe(true);
    expect(noticeOf(plan.report)).toEqual({
      ...CPD_NOTICE,
      reason: 'the engine failed: panicked',
      failed: true,
    });
    expect(cpdOnEngine(plan, environment, { run: writing })).toBe(true);
    expect(noticeOf(plan.report)).toBeUndefined();
  });

  it('leaves a module without directories to CPD and clears the old report', () => {
    const { plan, environment } = setup();
    const run: EngineStart = () => {
      throw new Error('not called');
    };
    expect(cpdOnEngine({ ...plan, directories: [] }, environment, { run })).toBe(false);
    expect(existsSync(plan.report)).toBe(false);
  });

  it('reads the plan and the environment it is given', () => {
    expect(cpdPlanOf({ report: 'r.xml', directories: ['a', 'b'] })).toEqual({
      report: 'r.xml',
      directories: ['a', 'b'],
    });
    expect(environmentOf({ A: 'x', B: 1 })).toEqual({ A: 'x', B: undefined });
    expect(environmentOf(undefined)).toEqual({});
  });
});
