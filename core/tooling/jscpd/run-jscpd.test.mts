import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { insideReportRoot } from './run-jscpd.mts';

describe('a report path', () => {
  it('stays under the report root', () => {
    expect(insideReportRoot('/reports', 'jscpd', '0')).toBe(path.resolve('/reports/jscpd/0'));
  });

  it('is refused when it leaves the report root', () => {
    expect(() => insideReportRoot('/reports', '..', 'other')).toThrow(
      `Report path escapes ${path.resolve('/reports')}: ${path.resolve('/other')}`,
    );
  });
});
