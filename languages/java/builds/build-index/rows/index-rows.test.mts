import { writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../../../shared/test-support/temp-projects.mts';
import { INDEX_REPORT } from '../index-run.mts';
import { buildIndexFindings } from './index-rows.mts';

const projectWith = useTempProjects('nitpicker-index-rows-');
const SOURCE = 'core/src/main/java/app/Shop.java';

function findingsFor(rows: readonly object[]) {
  const projectRoot = projectWith({ [SOURCE]: '' });
  const report = path.join(projectRoot, INDEX_REPORT);
  const placed = rows.map((row) => ({ source: path.join(projectRoot, SOURCE), ...row }));
  writeFileSync(report, JSON.stringify({ findings: placed }));
  return buildIndexFindings({ projectRoot, report });
}

const ROW = {
  rule: 'structure/unread-setting',
  line: 4,
  symbol: 'app.Shop#retryLimit',
  values: { key: 'shop.retry-limit' },
};

describe('buildIndexFindings', () => {
  it('turns a row of the build index into a report-only finding', () => {
    expect(findingsFor([ROW])).toEqual([
      expect.objectContaining({
        tool: 'structure',
        rule: 'unread-setting',
        path: SOURCE,
        identity: 'symbol:app.Shop#retryLimit',
        symbol: 'app.Shop#retryLimit',
        location: { line: 4 },
        classification: 'descriptive',
        message:
          'The setting shop.retry-limit is bound to app.Shop#retryLimit, and nothing in the build reads it, so changing it does nothing. Use it where it was meant to apply, or delete it.',
      }),
    ]);
  });

  it('leaves out a row of a rule this version does not know', () => {
    expect(findingsFor([{ ...ROW, rule: 'structure/later-rule' }])).toEqual([]);
  });

  it('reports nothing when the index was not written', () => {
    const projectRoot = projectWith({ [SOURCE]: '' });

    expect(
      buildIndexFindings({ projectRoot, report: path.join(projectRoot, INDEX_REPORT) }),
    ).toEqual([]);
  });
});
