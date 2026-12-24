import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { LINES_VARIABLE, REPORT_VARIABLE, ROOT_VARIABLE } from '../console-report.mts';
import testConsoleReporter from './jest-reporter.config.mts';
import { mochaHooks } from './mocha-capture.config.mts';

describe('the files the test runners load by path', () => {
  let directory: string;

  beforeEach(() => {
    directory = mkdtempSync(path.join(tmpdir(), 'config-entries-'));
    vi.stubEnv(ROOT_VARIABLE, '/work/app');
  });

  afterEach(() => {
    vi.restoreAllMocks();
    vi.unstubAllEnvs();
    rmSync(directory, { recursive: true, force: true });
  });

  it('gives Jest a reporter that writes the report named by the environment', () => {
    const reportPath = path.join(directory, 'report.json');
    vi.stubEnv(REPORT_VARIABLE, reportPath);

    const reporter = testConsoleReporter();
    reporter.onTestResult(
      {},
      { testFilePath: '/work/app/a.test.js', console: [{ type: 'warn', message: 'careful' }] },
    );
    reporter.onRunComplete();

    expect(JSON.parse(readFileSync(reportPath, 'utf8'))).toEqual({
      entries: [{ file: '/work/app/a.test.js', test: '', messages: ['careful'] }],
    });
  });

  it('leaves the console alone when Mocha is started without a script', async () => {
    vi.stubEnv(LINES_VARIABLE, path.join(directory, 'lines'));
    vi.spyOn(process, 'argv', 'get').mockReturnValue([process.execPath]);
    const { warn } = console;

    expect(await mochaHooks()).toEqual({});
    expect(console.warn).toBe(warn);
  });

  it('gives Mocha a root hook plugin that adds no hooks and leaves the console without a lines file', async () => {
    vi.stubEnv(LINES_VARIABLE, '');
    const { warn } = console;

    expect(await mochaHooks()).toEqual({});
    expect(console.warn).toBe(warn);
  });
});
