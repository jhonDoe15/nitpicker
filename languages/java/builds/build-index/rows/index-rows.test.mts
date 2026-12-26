import { writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../../../shared/test-support/temp-projects.mts';
import { INDEX_REPORT } from '../index-run.mts';
import { buildIndexFindings } from './index-rows.mts';

const projectWith = useTempProjects('nitpicker-index-rows-');
const SOURCE = 'core/src/main/java/app/Shop.java';

function findingsFor(
  rows: readonly object[],
  files: Readonly<Record<string, string>> = {},
  compiled: readonly string[] = [],
) {
  const projectRoot = projectWith({ [SOURCE]: '', '.nitpicker/kept.txt': '', ...files });
  const report = path.join(projectRoot, '.nitpicker', INDEX_REPORT);
  const placed = rows.map((row) => ({ source: path.join(projectRoot, SOURCE), ...row }));
  const sources = compiled.map((file) => path.join(projectRoot, file));
  writeFileSync(report, JSON.stringify({ findings: placed, sources }));
  return buildIndexFindings({ projectRoot, report });
}

const ROW = {
  rule: 'structure/unread-setting',
  line: 4,
  symbol: 'app.Shop#retryLimit',
  values: { key: 'shop.retry-limit' },
};

const DELETE = 'Delete it, with any test of it.';
const ALLOWED = 'Use it where it was meant to apply, or delete it.';
const MESSAGE =
  'The setting shop.retry-limit is bound to app.Shop#retryLimit, and nothing in the build reads it, ' +
  `so changing it does nothing. ${ALLOWED} If this is intended, add ` +
  `{"rule":"structure/unread-setting","paths":["${SOURCE}"],"reason":"..."} ` +
  'to "exceptions" in nitpicker.config.json.';

describe('buildIndexFindings', () => {
  it('turns a row of the build index into a report-only finding', () => {
    expect(findingsFor([ROW])).toEqual([
      {
        tool: 'structure',
        rule: 'unread-setting',
        path: SOURCE,
        identity: 'symbol:app.Shop#retryLimit',
        symbol: 'app.Shop#retryLimit',
        location: { line: 4 },
        classification: 'descriptive',
        message: MESSAGE,
        allowedForm: ALLOWED,
      },
    ]);
  });

  it('says how many implementations do not read a parameter', () => {
    const values = { method: 'quote', parameter: 'channel', implementations: '2' };
    const symbol = 'app.Rate#quote(int, String):channel';
    const allowedForm = 'Remove it from the interface, the implementations and the callers.';

    expect(findingsFor([{ rule: 'coupling/unread-parameter', line: 3, symbol, values }])).toEqual([
      {
        tool: 'coupling',
        rule: 'unread-parameter',
        path: SOURCE,
        identity: `symbol:${symbol}`,
        symbol,
        location: { line: 3 },
        classification: 'descriptive',
        message:
          `No implementation of \`quote\` reads \`channel\` (2 checked). ${allowedForm} ` +
          'If this is intended, add ' +
          `{"rule":"coupling/unread-parameter","paths":["${SOURCE}"],"reason":"..."} ` +
          'to "exceptions" in nitpicker.config.json.',
        allowedForm,
      },
    ]);
  });

  it('drops a whole circle when a page calls one method of it', () => {
    const row = (symbol: string, circle?: string) => ({
      rule: 'coupling/unused-method',
      line: 7,
      symbol,
      values: { callers: 'nothing in the build calls it' },
      ...(circle === undefined ? {} : { circle }),
    });
    const rows = [
      row('app.Shop#even(int)', 'app.Shop#even(int)'),
      row('app.Shop#odd(int)', 'app.Shop#even(int)'),
      row('app.Shop#first(int)', 'app.Shop#first(int)'),
      row('app.Shop#second(int)', 'app.Shop#first(int)'),
      row('app.Shop#alone(int)'),
      row('app.Shop#shown(int)'),
    ];
    const page = { 'web/src/main/webapp/shop.jsp': '${shop.even(3)} ${shop.shown(3)}' };

    expect(findingsFor(rows, page).map(({ symbol }) => symbol)).toEqual([
      'app.Shop#first(int)',
      'app.Shop#second(int)',
      'app.Shop#alone(int)',
    ]);
  });

  it.each([
    ['nothing in the build calls it', 'app.Shop#stale(int)'],
    ['only tests call it', 'app.Shop$Till#stale(int)'],
  ])('words an unused method as "%s"', (callers, symbol) => {
    const row = { rule: 'coupling/unused-method', line: 7, symbol, values: { callers } };

    expect(findingsFor([row])).toEqual([
      {
        tool: 'coupling',
        rule: 'unused-method',
        path: SOURCE,
        identity: `symbol:${symbol}`,
        symbol,
        location: { line: 7 },
        classification: 'descriptive',
        message:
          `Method ${symbol} is not used: ${callers}. ${DELETE} Code outside this build is not seen. ` +
          `If this is intended, add {"rule":"coupling/unused-method","paths":["${SOURCE}"],"reason":"..."} ` +
          'to "exceptions" in nitpicker.config.json.',
        allowedForm: DELETE,
      },
    ]);
  });

  it('drops an unused method that another file of the project calls', () => {
    const row = {
      rule: 'coupling/unused-method',
      line: 7,
      symbol: 'app.Shop#stale(int)',
      values: { callers: 'nothing in the build calls it' },
    };

    expect(findingsFor([row, ROW], { 'samples/Demo.java': 'new Shop().stale(1);' })).toHaveLength(
      1,
    );
  });

  it('keeps an unused method when a source the index has read calls the same name on another class', () => {
    const row = {
      rule: 'coupling/unused-method',
      line: 7,
      symbol: 'app.Shop#empty()',
      values: { callers: 'nothing in the build calls it' },
    };
    const caller = 'core/src/main/java/app/Checkout.java';
    const code = 'class Checkout { Shop shop; Cart cart; void done() { cart.empty(); } }';

    expect(findingsFor([row], { [caller]: code }, [SOURCE, caller])).toHaveLength(1);
    expect(findingsFor([row], { [caller]: code }, [SOURCE])).toEqual([]);
    expect(findingsFor([row], { 'web/page.jsp': '${shop.empty()}' }, [SOURCE, caller])).toEqual([]);
  });

  it('leaves out a row of a source folder outside the project folder', () => {
    const outside = path.join(projectWith({ 'demo/Clock.java': '' }), 'demo/Clock.java');

    expect(findingsFor([{ ...ROW, source: outside }, ROW]).map((finding) => finding.path)).toEqual([
      SOURCE,
    ]);
  });

  it('leaves out a row that names no values', () => {
    expect(findingsFor([{ ...ROW, values: undefined }])).toEqual([]);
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
