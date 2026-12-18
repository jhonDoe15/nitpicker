import { describe, expect, it } from 'vitest';
import { summarize, summaryTable } from './summarize.mts';

const LOG = [
  '{"script":"core/project-worker.mts","tasks":3,"wallMs":9000,"userCpuMs":2500,"systemCpuMs":500,"peakRssMb":300}',
  JSON.stringify({
    script: 'core/diff/execution/processes/analyzer-host.mts',
    tasks: 1,
    userCpuMs: 900,
    systemCpuMs: 100,
    peakRssMb: 140,
  }),
  '{"script":"core/project-worker.mts","tasks":2,"wallMs":8000,"userCpuMs":2000,"systemCpuMs":1000,"peakRssMb":320}',
  '[]',
  '',
].join('\n');

describe('summarize', () => {
  it('sums the lines by script, costliest first', () => {
    expect(summarize(LOG)).toEqual([
      {
        script: 'core/project-worker.mts',
        processes: 2,
        tasks: 5,
        cpuMs: 6000,
        wallMs: 17_000,
        peakRssMb: 320,
      },
      {
        script: 'core/diff/execution/processes/analyzer-host.mts',
        processes: 1,
        tasks: 1,
        cpuMs: 1000,
        wallMs: 0,
        peakRssMb: 140,
      },
    ]);
  });

  it('prints the table the measurements use', () => {
    expect(summaryTable(summarize(LOG))).toBe(
      [
        '| Script | Processes | Tasks | CPU-s | CPU-s each | Peak RSS MB |',
        '| --- | ---: | ---: | ---: | ---: | ---: |',
        '| core/project-worker.mts | 2 | 5 | 6.0 | 3.00 | 320 |',
        '| core/diff/execution/processes/analyzer-host.mts | 1 | 1 | 1.0 | 1.00 | 140 |',
        '| **all Node processes** | 3 | | **7.0** | | |',
        '',
      ].join('\n'),
    );
  });
});
