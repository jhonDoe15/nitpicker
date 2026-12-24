import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { parseJson } from '../../../../../../shared/values/readers.mts';
import { MAIN_SOURCE_RULES } from '../pmd-rule-parts.mts';
import {
  ENGINE_RUN,
  engineRuleArguments,
  PRIVATE_REFLECTION_RULE,
  UNAWAITED_ASYNC_RULE,
  GIT_ENVIRONMENT_RULE,
  LIVE_JOB_RULE,
} from './rule-arguments.mts';

const folders: string[] = [];

function reportFolder(): string {
  const folder = mkdtempSync(path.join(tmpdir(), 'rule-arguments-'));
  folders.push(folder);
  return folder;
}

afterEach(() => {
  for (const folder of folders.splice(0)) {
    rmSync(folder, { recursive: true, force: true });
  }
});

describe('the rules of an engine PMD call', () => {
  const always = [
    '_XPath',
    PRIVATE_REFLECTION_RULE,
    UNAWAITED_ASYNC_RULE,
    GIT_ENVIRONMENT_RULE,
    LIVE_JOB_RULE,
  ];

  it('hands the class path of the main sources over in a run file', () => {
    const reportDir = reportFolder();
    const mainClasspath = ['/m2/spring-boot-3.5.5.jar', '/m2/jakarta.validation-api-3.0.2.jar'];
    const file = path.join(reportDir, ENGINE_RUN);

    expect(engineRuleArguments({ reportDir, mainSources: ['/src'], mainClasspath })).toEqual([
      ...['--rules', [...always, ...MAIN_SOURCE_RULES].join(',')],
      ...['--main-roots', '/src'],
      ...['--run', file],
    ]);
    expect(parseJson(readFileSync(file, 'utf8'))).toEqual({ 'main-classpath': mainClasspath });
  });

  it('gives no class path when it is unknown, and no main rules without main sources', () => {
    const reportDir = reportFolder();

    expect(engineRuleArguments({ reportDir, mainSources: ['/src'] })).not.toContain('--run');
    expect(engineRuleArguments({ reportDir, mainClasspath: ['/a.jar'] })).toEqual([
      '--rules',
      always.join(','),
    ]);
  });
});
