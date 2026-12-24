import { writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../../../shared/test-support/temp-projects.mts';
import { settledBodies } from './open-bodies.mts';

const projectWith = useTempProjects('nitpicker-open-bodies-');
const RATE = 'lib/RateClient#findRate(I)I';
const asked = { verdict: 'unsettled', line: 3, bodies: [RATE, 'lib/RateClient#scaled(I)I'] };
const exempt = { verdict: 'exempt', line: 4 };
const known = [{ id: ':lib', unknown: null }];

function settled(index: unknown) {
  const report = path.join(projectWith({ 'A.java': '' }), 'build-index.json');
  writeFileSync(report, JSON.stringify(index));
  return settledBodies([asked, exempt], report);
}

describe('settledBodies', () => {
  it('exempts a call when no module of the whole build overrides a body it runs', () => {
    expect(settled({ modules: known, openBodies: ['lib/Other#findRate(I)I'] })).toEqual([
      { ...asked, verdict: 'exempt' },
      exempt,
    ]);
  });

  it.each([
    ['a body is overridden', { modules: known, openBodies: [RATE] }],
    ['the type is declared twice', { modules: known, openBodies: ['lib/RateClient'] }],
    [
      'a module is unknown',
      { modules: [...known, { id: ':app', unknown: 'module :app is not whole' }], openBodies: [] },
    ],
    ['the index holds no module', { modules: [], openBodies: [] }],
  ])('leaves the call unanswered when %s', (_name, index) => {
    expect(settled(index)).toEqual([exempt]);
  });

  it('leaves the call unanswered without an index', () => {
    expect(settledBodies([asked, exempt], undefined)).toEqual([exempt]);
    expect(settledBodies([asked, exempt], 'absent.json')).toEqual([exempt]);
  });

  it('never exempts a question that names no body', () => {
    const report = path.join(projectWith({ 'A.java': '' }), 'build-index.json');
    writeFileSync(report, JSON.stringify({ modules: known, openBodies: [] }));

    expect(settledBodies([{ verdict: 'unsettled' }], report)).toEqual([]);
  });
});
