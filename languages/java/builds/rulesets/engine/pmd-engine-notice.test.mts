import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../../../shared/test-support/temp-projects.mts';
import {
  NO_ENGINE_REASON,
  noJdkReason,
} from '../../../../../shared/engine/notices/engine-notices.mts';
import { parseJson } from '../../../../../shared/values/readers.mts';
import { ENGINE_SARIF, pmdRulesetsWithEngine } from './pmd-engine.mts';
import { engineWriting } from '../../test-support/engine-writing.mts';
import { engineSetup, loadsFine, NO_FINDINGS } from '../../test-support/pmd-engine-setup.mts';

const projectWith = useTempProjects('nitpicker-pmd-engine-notice-');

const PMD_NOTICE = {
  step: 'pmd',
  tool: 'pmd',
  label: 'PMD',
  unchecked: "nitpicker's PMD rules that run on the engine",
};

function setup(): ReturnType<typeof engineSetup> {
  return engineSetup(projectWith);
}

function noticeIn(reportDir: string): unknown {
  const file = path.join(reportDir, 'engine-notice-pmd.json');
  return existsSync(file) ? parseJson(readFileSync(file, 'utf8')) : undefined;
}

describe('pmdRulesetsWithEngine without a working engine', () => {
  it('leaves PMD its own rules and the project ruleset, with a notice, when the engine is off, fails or reads no JDK', () => {
    const { plan, environment } = setup();
    const failing = () => ({ status: 2, stdout: '', stderr: 'no' });
    const unexpected = () => {
      throw new Error('the engine must not start');
    };
    writeFileSync(path.join(plan.reportDir, ENGINE_SARIF), 'stale');
    const coded = [path.join(plan.reportDir, 'pmd-0-coded.xml'), ...plan.project];

    expect(pmdRulesetsWithEngine(plan, { NITPICKER_ENGINE: 'off' }, { run: unexpected })).toEqual(
      coded,
    );
    expect(existsSync(path.join(plan.reportDir, ENGINE_SARIF))).toBe(false);
    expect(noticeIn(plan.reportDir)).toEqual({
      ...PMD_NOTICE,
      reason: NO_ENGINE_REASON,
      failed: false,
    });
    expect(
      pmdRulesetsWithEngine(plan, environment, { run: failing, loadCheck: loadsFine }),
    ).toEqual(coded);
    expect(noticeIn(plan.reportDir)).toEqual({
      ...PMD_NOTICE,
      reason: 'the engine failed: no',
      failed: true,
    });
    expect(
      pmdRulesetsWithEngine({ ...plan, javaHome: plan.reportDir }, environment, {
        run: unexpected,
        loadCheck: loadsFine,
      }),
    ).toEqual(coded);
    expect(noticeIn(plan.reportDir)).toEqual({
      ...PMD_NOTICE,
      reason: noJdkReason(plan.reportDir),
      failed: false,
    });
    expect(existsSync(path.join(plan.reportDir, ENGINE_SARIF))).toBe(false);
  });

  it('names the exit status when the engine fails without a word', () => {
    const { plan, environment } = setup();
    const mute = () => ({ status: 2, stdout: '', stderr: '' });

    pmdRulesetsWithEngine(plan, environment, { run: mute, loadCheck: loadsFine });

    expect(noticeIn(plan.reportDir)).toEqual({
      ...PMD_NOTICE,
      reason: 'the engine failed: exit status 2',
      failed: true,
    });
  });

  it('writes a failure notice when the engine ends well without a report it can read', () => {
    const { plan, environment } = setup();
    const silent = () => ({ status: 0, stdout: '', stderr: '' });
    const garbled = () => {
      writeFileSync(path.join(plan.reportDir, 'pmd-engine-report.json'), '{"findings": [');
      return silent();
    };
    const coded = [path.join(plan.reportDir, 'pmd-0-coded.xml'), ...plan.project];
    const report = path.join(plan.reportDir, 'pmd-engine-report.json');
    writeFileSync(report, '{"findings": []}');

    expect(pmdRulesetsWithEngine(plan, environment, { run: silent, loadCheck: loadsFine })).toEqual(
      coded,
    );
    expect(noticeIn(plan.reportDir)).toEqual({
      ...PMD_NOTICE,
      reason: `the engine failed: ENOENT: no such file or directory, open '${report}'`,
      failed: true,
    });
    expect(
      pmdRulesetsWithEngine(plan, environment, { run: garbled, loadCheck: loadsFine }),
    ).toEqual(coded);
    expect(existsSync(path.join(plan.reportDir, ENGINE_SARIF))).toBe(false);
  });

  it('drops the notice once the engine answers again', () => {
    const { plan, environment } = setup();
    pmdRulesetsWithEngine(plan, { NITPICKER_ENGINE: 'off' });

    pmdRulesetsWithEngine(plan, environment, {
      run: engineWriting(NO_FINDINGS, []),
      loadCheck: loadsFine,
    });

    expect(noticeIn(plan.reportDir)).toBeUndefined();
  });
});
