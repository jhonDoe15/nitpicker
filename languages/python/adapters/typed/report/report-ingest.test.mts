import { describe, expect, it } from 'vitest';
import { typeFindings } from './report-ingest.mts';
import { readManifest } from './report-views.mts';

describe('reading the reports of a run', () => {
  it('refuses the report of a type checker it does not know', () => {
    expect(() => typeFindings({ checker: 'pytype', output: '' }, [])).toThrow(
      'Unknown type checker: pytype',
    );
  });

  it('refuses a manifest without a formatter', () => {
    expect(() => readManifest('{}')).toThrow('The manifest report is malformed');
  });
});
