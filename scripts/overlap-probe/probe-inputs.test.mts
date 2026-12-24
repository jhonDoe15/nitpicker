import { describe, expect, it } from 'vitest';
import { driftReport, runOptions, sourcesOf } from './probe-inputs.mts';

describe('the inputs of the overlap probe', () => {
  it('keeps the text sources and drops the rest', () => {
    expect(sourcesOf({ 'A.java': 'class A {}', size: 1 })).toEqual({ 'A.java': 'class A {}' });
    expect(sourcesOf(undefined)).toEqual({});
  });

  it('reads the build tool options that are given', () => {
    expect(runOptions(['--gradle=/opt/gradle', '--check'])).toEqual({ gradle: '/opt/gradle' });
  });

  it('lists what was removed, added and closed', () => {
    const report = driftReport({ added: ['a'], removed: ['r'], closedGaps: ['g'] });

    expect(report.split('\n').slice(1)).toEqual([
      '- r',
      '+ a',
      'engine reports it now, remove it from ENGINE_GAPS: g',
    ]);
  });
});
