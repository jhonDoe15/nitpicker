import { FIXED_SLEEP_RULE } from '../../../../../catalog/rules/review-rule-names.mts';
import { describe, expect, it } from 'vitest';
import { argument, importOf, klass, run, summary } from '../../test-support/facts.mts';
import type { FileFacts, WaitFact } from '../../test-support/facts.mts';
import { testFile, type Loose } from '../../test-support/loose-facts.mts';
import { testWaitFindings } from '../test-waits.mts';
import { productionTypeResolver } from '../../production-types.mts';
import { fn, wait } from './test-support/wait-facts.mts';

const SLEPT = `${FIXED_SLEEP_RULE} SampleTest.waits 5`;
const TEST_CLASS = {
  k: 'class',
  name: 'SampleTest',
  qualified: 'SampleTest',
  supers: [],
  visibility: 'public',
};

function waitsIn(waits: WaitFact[], extra: Loose = {}): string[] {
  const files = [
    testFile({
      classes: [klass('SampleTest')],
      functions: [fn('waits', { owner: 'SampleTest', annotations: ['Test'] })],
      waits,
      ...extra,
    }),
  ];
  return summary(
    run(testWaitFindings, files, {
      isProduction: productionTypeResolver({ files, projectRoot: '/nonexistent' }),
    }),
  );
}

const imports = (...paths: string[]): Partial<FileFacts> => ({
  imports: paths.map((path) => importOf(path)),
});

describe('waits that need their receiver or import to count', () => {
  it.each([
    { name: 'wait', overrides: { qualifier: 'lock' }, imported: '' },
    { name: 'after', overrides: { qualifier: undefined }, imported: 'org.mockito.Mockito.after' },
    {
      name: 'waitForTimeout',
      overrides: { qualifier: 'page' },
      imported: 'com.microsoft.playwright.Page',
    },
    {
      name: 'sleep',
      overrides: { qualifier: undefined },
      imported: 'java.util.concurrent.TimeUnit',
    },
  ])('judges $name', ({ name, overrides, imported }) => {
    const found = waitsIn([wait(name, overrides)], imported === '' ? {} : imports(imported));

    expect(found).toEqual(name === 'sleep' ? [] : [SLEPT]);
  });

  it.each([
    { name: 'parkNanos', overrides: { qualifier: undefined }, imported: '' },
    { name: 'delay', overrides: { qualifier: 'queue' }, imported: '' },
    { name: 'after', overrides: { qualifier: 'clock' }, imported: 'org.mockito.Mockito' },
    { name: 'waitForTimeout', overrides: { qualifier: 'page' }, imported: '' },
    { name: 'continually', overrides: { qualifier: undefined }, imported: '' },
  ])('leaves $name alone', ({ name, overrides, imported }) => {
    expect(waitsIn([wait(name, overrides)], imported === '' ? {} : imports(imported))).toEqual([]);
  });

  it('leaves a sleep in a polling loop or in the run of a thread', () => {
    const loop = { k: 'loop', condition: 'queue.isEmpty()', supers: [] };
    const thread = { k: 'class', name: 'Poller', qualified: 'Poller', supers: ['Thread'] };

    expect(
      waitsIn([
        wait('sleep', { scopes: [loop, TEST_CLASS] }),
        wait('sleep', { scopes: [{ k: 'fun', name: 'run', supers: [] }, thread] }),
      ]),
    ).toEqual([]);
  });

  it('names a class that has no qualified name and reads a function without annotations', () => {
    const anonymous = { k: 'class', name: 'Probe', supers: [] };
    const helper = Object.assign(fn('help', { owner: 'SampleTest' }), { annotations: undefined });

    expect(
      waitsIn(
        [
          wait('sleep', {
            scopes: [{ k: 'fun', name: 'waits', supers: [] }, anonymous],
            arguments: [argument('100')],
          }),
        ],
        { functions: [helper] },
      ),
    ).toEqual([`${FIXED_SLEEP_RULE} Probe.waits 5`]);
  });

  it('ignores a wait without a time and a call that no classifier knows', () => {
    const untimed = Object.assign(wait('wait', { qualifier: 'lock' }), { arguments: [] });

    expect(waitsIn([untimed, wait('park')])).toEqual([]);
  });

  it('takes a delay that the file declares for another one', () => {
    const own = fn('delay', { owner: 'SampleTest' });

    expect(waitsIn([wait('delay')], { functions: [own] })).toEqual([]);
  });

  it('reads a class whose functions record no annotations', () => {
    const helper = Object.assign(fn('help', { owner: 'SampleTest' }), { annotations: undefined });

    expect(waitsIn([wait('sleep')], { functions: [helper] })).toEqual([SLEPT]);
  });

  it('reads no waits from a file that records none', () => {
    expect(waitsIn([], { waits: undefined })).toEqual([]);
  });
});
