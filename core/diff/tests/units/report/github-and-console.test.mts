import path from 'node:path';
import { readFileSync, writeFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { renderDiffSummary } from '../../../reporting/github/diff-summary.mts';
import { renderSnapshotSummary } from '../../../reporting/github/snapshot-summary.mts';
import { ruleTable, toolErrorList, truncated } from '../../../reporting/github/markdown.mts';
import { annotationLines } from '../../../reporting/github/workflow-commands.mts';
import { SUMMARY_LIMIT_BYTES, writeGithubOutput } from '../../../reporting/github/emit.mts';
import { renderConsoleSummary } from '../../../reporting/summary.mts';
import { TESTS_FAILED_RULE } from '../../../../../shared/rules/finding-parts.mts';
import { temporaryRootMaker } from '../../../../test-support/temporary-roots.mts';
import { bareReport } from '../../../reporting/test-support/bare-report.mts';

const temporaryRoot = temporaryRootMaker('nitpicker-summary-');
const context = { linkBase: undefined, projectPrefix: '' };
const failing = (tool: string) => ({ tool, rule: TESTS_FAILED_RULE, message: `${tool} tests:` });
const headlineOf = (markdown: string) => markdown.split('\n')[2];

describe('the headline of a change summary', () => {
  it('names one failing test run as a tool error without a snapshot', () => {
    const report = bareReport({ toolErrors: [failing('coverage')] });

    expect(headlineOf(renderDiffSummary(report, context))).toBe('**✖ coverage tests**');
  });

  it('says several test runs fail', () => {
    const report = bareReport({ toolErrors: [failing('a'), failing('b')] });

    expect(headlineOf(renderDiffSummary(report, context))).toBe(
      '**✖ Tests fail in more than one test run**',
    );
  });

  it.each([
    ['skippedAll', '**✓ No analyzer reads the changed files; nothing to check**'],
    ['noChanges', '**✓ No changes since the merge base; nothing to check**'],
  ])('says there was nothing to check for %s', (field, headline) => {
    const report = { ...bareReport(), summary: { [field]: true } };

    expect(headlineOf(renderDiffSummary(report, context))).toBe(headline);
  });

  it.each(['skippedAll', 'noChanges'])('reports a tool error although %s is set', (field) => {
    const report = {
      ...bareReport({ toolErrors: [{ tool: 't', message: 'broke' }] }),
      summary: { [field]: true },
    };

    expect(headlineOf(renderDiffSummary(report, context))).toBe(
      '**✖ Incomplete: no new enforceable findings, but a tool failed**',
    );
  });

  it('counts one finding held at its base value in the singular', () => {
    const report = bareReport({ unchangedFindings: [{ heldAtBase: 2 }] });

    const held = renderDiffSummary(report, context)
      .split('\n')
      .filter((line) => line.startsWith('1 finding in touched code'));

    expect(held).toStrictEqual(['1 finding in touched code is still over a limit or lint rule']);
  });
});

describe('the summary of a full run', () => {
  it('names the project and a failed tool', () => {
    const report = { summary: {}, findings: [], toolErrors: [{ tool: 't', message: 'broke' }] };

    const [title, , headline] = renderSnapshotSummary(report, {
      linkBase: undefined,
      projectPrefix: 'app/',
    }).split('\n');

    expect([title, headline]).toStrictEqual([
      '## nitpicker full run `app/`',
      '**✖ Incomplete: no enforceable findings, but a tool failed**',
    ]);
  });
});

describe('markdown pieces', () => {
  const entry = (rule: string, classification = 'enforceable') => ({
    tool: 't',
    rule,
    classification,
  });

  it('does not split a character made of two units', () => {
    expect(truncated('ab😀cd', 3)).toBe('ab...');
  });

  it('orders rules by enforceable, then descriptive findings and cuts after forty', () => {
    const rules = Array.from({ length: 41 }, (_, index) => entry(`r${String(100 + index)}`));
    const table = ruleTable([...rules, entry('r140', 'descriptive'), entry('r139')]);

    expect(table.slice(2, 4)).toStrictEqual([
      '| `t` | `r139` | 2 | 0 |',
      '| `t` | `r140` | 1 | 1 |',
    ]);
    expect(table.at(-2)).toBe('1 more rules in `report.txt`.');
  });

  it('has no rule table without findings', () => {
    expect(ruleTable([])).toStrictEqual([]);
  });

  it('names a tool error without a snapshot by its tool', () => {
    expect(toolErrorList([{ tool: 'pmd', message: 'broke' }]).at(-2)).toBe('- `pmd`: broke');
  });
});

describe('annotations beyond the limit', () => {
  it.each([
    [11, '1 more problem is not annotated'],
    [12, '2 more problems are not annotated'],
  ])('notes what %i findings leave out', (count, note) => {
    const findings = Array.from({ length: count }, () => ({ path: 'a', message: 'm' }));

    const last = annotationLines({ findings, toolErrors: [], projectPrefix: '' }).at(-1);

    expect(last?.split('::')[2]?.startsWith(note)).toBe(true);
  });
});

describe('a job summary file that is already full', () => {
  it('gets nothing appended', () => {
    const root = temporaryRoot();
    const summary = path.join(root, 'summary.md');
    writeFileSync(summary, 'x'.repeat(SUMMARY_LIMIT_BYTES));
    const silent = { write: () => true };

    writeGithubOutput({
      kind: 'diff',
      report: bareReport(),
      projectRoot: root,
      environment: { GITHUB_STEP_SUMMARY: summary, NITPICKER_GITHUB_OUTPUT: 'on' },
      stdout: silent,
      stderr: silent,
    });

    expect(readFileSync(summary).length).toBe(SUMMARY_LIMIT_BYTES);
  });
});

describe('a console summary of an unchanged checkout', () => {
  it('still reports the tools that failed', () => {
    const report = {
      ...bareReport({ toolErrors: [{ tool: 'pmd', message: 'broke' }] }),
      summary: { noChanges: true, requestedBaseRef: 'main', mergeBaseSha: 'abc' },
    };

    const text = renderConsoleSummary(report, {
      color: false,
      details: false,
      diagnosticsPath: 'r',
    });

    expect(text.split('\n')[0]).toBe('No changes since main (abc); nothing to check.');
    expect(text.split('\n').filter((line) => line.includes('pmd'))).toEqual(['  pmd: broke']);
  });
});
