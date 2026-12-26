import { describe, expect, it } from 'vitest';
import { buildViews, factsView, memoizer } from './build-view.mts';
import { checkedRecording } from './design/test-support/design-support.mts';
import { findingFactory } from './finding/review-finding.mts';
import { annotationNamed, compactType } from './kotlin-facts.mts';
import { productionTypeResolver } from './production-types.mts';
import { readKotlinReviewFindings } from './review-findings.mts';
import { routeOf } from './test-support/facts.mts';
import { file, klass } from './test-support/loose-facts.mts';

describe('Kotlin fact helpers', () => {
  it('finds an annotation written as a name or as a record', () => {
    const names = new Set(['Test']);

    expect(annotationNamed(['Test'], names)).toBe(true);
    expect(annotationNamed([{ name: 'Test' }], names)).toBe(true);
    expect(annotationNamed([{}, { name: 'Other' }], names)).toBe(false);
  });

  it('compacts a missing type to nothing', () => {
    expect(compactType(undefined)).toBe('');
  });

  it('refuses a memo read back as another kind', () => {
    const memo = memoizer();
    const isText = (value: unknown): value is string => typeof value === 'string';
    const isNumber = (value: unknown): value is number => typeof value === 'number';
    memo('owners', () => 'text', isText);

    expect(() => memo('owners', () => 1, isNumber)).toThrow(
      new TypeError('memo owners holds another kind of value'),
    );
  });

  it('views a listed module without a manifest as one with an empty manifest', () => {
    const view = buildViews()({
      projectRoot: '/nonexistent',
      reportRoot: '/nonexistent/reports',
      manifest: {},
      modules: [{ reportRoot: '/nonexistent/reports' }],
    });

    expect(view.modules).toEqual([
      {
        reportRoot: '/nonexistent/reports',
        path: undefined,
        manifest: {},
        facts: { files: [], skipped: [] },
      },
    ]);
    expect(view.mentionedInJava('Order')).toBe(false);
  });

  it('resolves a type by its explicit import', () => {
    const declared = file({
      package: 'shop',
      classes: [klass('Order', { qualified: 'Order' })],
    });
    const isProduction = productionTypeResolver({
      files: [declared],
      projectRoot: '/nonexistent',
    });
    const importing = (path: string) =>
      file({ package: 'tests', imports: [{ path, alias: undefined, all: false }] });

    expect(isProduction('Order', importing('shop.Order'))).toBe(true);
    expect(isProduction('Order', importing('other.Order'))).toBe(false);
  });

  it('rejects a design recording without types and callables', () => {
    expect(() => checkedRecording('kotlin-design', { types: [] })).toThrow(
      new TypeError('kotlin-design has no recorded design facts'),
    );
  });

  it('stops when the facts of a report folder were never read', () => {
    const buildViews = () => factsView({ modules: [], mentionedInJava: () => false });
    const context = {
      reportRoot: '/reports/app',
      projectRoot: '/nonexistent',
      manifest: {},
      buildViews,
    };

    expect(() => readKotlinReviewFindings(context)).toThrow(
      new TypeError('no Kotlin facts were read for /reports/app'),
    );
  });
});

describe('Kotlin finding factory', () => {
  it('still prints the exception route when a rule has no message', () => {
    const made = findingFactory()({
      rule: 'Rule',
      file: 'A.kt',
      line: 2,
      symbol: 'load',
      message: undefined,
    });

    expect(routeOf(made.message)).toBe(
      'If this is intended, add {"rule":"pmd/Rule","paths":["A.kt"],"reason":"..."} ' +
        'to "exceptions" in nitpicker.config.json.',
    );
  });
});
