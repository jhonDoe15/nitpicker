import { spawnSync } from 'node:child_process';
import { cpSync, mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { INIT_SCRIPT } from '../../../catalog/java-build.mts';
import { fieldOf, listOf, numberOr, textOf } from '../../../../../shared/values/readers.mts';
import { readPmdReport } from '../../reporting/sarif/engine/pmd-engine-findings.mts';
import { readSarifReport } from '../../reporting/sarif/sarif-reports.mts';
import { enabled, gradle } from '../__tests__/spring-project.mts';

const fixture = path.resolve(import.meta.dirname, '../../fixtures/spring-plain-jpa-project');

describe.skipIf(!enabled)('Spring rules on a Spring project without Spring Data', () => {
  let projectRoot: string | undefined;

  beforeAll(() => {
    projectRoot = path.join(mkdtempSync(path.join(tmpdir(), 'nitpicker-plain-jpa-')), 'shop');
    cpSync(fixture, projectRoot, { recursive: true });
    const result = spawnSync(
      gradle,
      ['--console=plain', '--quiet', '-I', INIT_SCRIPT, 'nitpickerPmd'],
      {
        cwd: projectRoot,
        encoding: 'utf8',
        timeout: 180_000,
      },
    );
    if (result.status !== 0) {
      throw new Error(`Gradle failed: ${result.stderr}`);
    }
  }, 300_000);

  afterAll(() => {
    if (projectRoot !== undefined) {
      rmSync(path.dirname(projectRoot), { recursive: true, force: true });
    }
  });

  it('leaves plain entity manager code to IoCallInLoop and reports no Spring Data or bean rule', () => {
    const reportRoot = path.join(String(projectRoot), 'build', 'nitpicker');
    const [run] = listOf(fieldOf(readPmdReport(reportRoot, readSarifReport), 'runs'));
    const rules = listOf(fieldOf(run, 'results')).map((result) =>
      textOf(fieldOf(result, 'ruleId')),
    );

    expect(rules.filter((rule) => /^(SpringData|SpringTypedConfiguration)/u.test(rule))).toEqual(
      [],
    );
    const loops = listOf(fieldOf(run, 'results'))
      .filter((result) => textOf(fieldOf(result, 'ruleId')) === 'IoCallInLoop')
      .map((result) => {
        const [location] = listOf(fieldOf(result, 'locations'));
        const region = fieldOf(fieldOf(location, 'physicalLocation'), 'region');
        return numberOr(fieldOf(region, 'startLine'), 0);
      });
    expect(loops).toEqual([15, 33]);
  });
});
