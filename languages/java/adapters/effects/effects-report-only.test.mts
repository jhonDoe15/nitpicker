import { describe, expect, it } from 'vitest';
import { effectsRoot } from './__tests__/effects-roots.mts';
import { readEffectsFindings } from './test-support/located-findings.mts';

const lost = {
  rule: 'LostUpdate',
  className: 'shop.Till',
  fileName: 'Till.java',
  line: 12,
  method: 'Till.useOnceMore',
  detail: 'Till.useOnceMore|Voucher.uses',
  value: 'Voucher.uses',
  library: 'jpa',
  reason: 'none',
};
const checked = {
  ...lost,
  rule: 'CheckThenWriteWithoutLock',
  line: 13,
  detail: 'Till.useOnceMore|Vouchers.findById()|Vouchers.save()',
  read: 'Vouchers.findById()',
  write: 'Vouchers.save()',
};

function classes(violations: unknown[]): unknown[] {
  const root = effectsRoot('nitpicker-effects-report-only-', { violations });
  const resolvePath = () => 'src/main/java/shop/Till.java';
  return readEffectsFindings(root, { resolvePath }).map(({ rule, classification }) => [
    rule,
    classification,
  ]);
}

describe('report-only effects rules', () => {
  it('lists a lost update without failing the run', () => {
    expect(classes([lost])).toEqual([['LostUpdate', 'descriptive']]);
  });

  it('lists a last day that is left out without failing the run', () => {
    const { library: _, ...place } = lost;
    const leftOut = { ...place, rule: 'LastDayLeftOut', value: 'Payment.paidAt', reason: 'picked' };

    expect(classes([leftOut])).toEqual([['LastDayLeftOut', 'descriptive']]);
  });

  it('lists a not found answer that is never given without failing the run', () => {
    const { library: _, value: __, reason: ___, ...place } = lost;
    const dead = { ...place, rule: 'NotFoundNeverThrown', repository: 'Vouchers' };

    expect(classes([dead])).toEqual([['NotFoundNeverThrown', 'descriptive']]);
  });

  it('leaves a lost update to the older rule that reports the same store', () => {
    const { rule } = checked;

    expect(classes([checked, { ...lost, alsoReportedBy: rule }])).toEqual([[rule, 'enforceable']]);
  });
});
