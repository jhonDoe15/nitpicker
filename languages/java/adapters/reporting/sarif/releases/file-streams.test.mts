import { describe, expect, it } from 'vitest';
import { withoutIdleFileStreams } from './file-streams.mts';

const log = {
  version: '2.1.0',
  runs: [{ results: [{ ruleId: 'AvoidFileStream' }, { ruleId: 'UnboundedWait' }] }],
};

const rules = (compiler: unknown) =>
  withoutIdleFileStreams(log, compiler).runs?.[0]?.results?.map(({ ruleId }) => ruleId);

describe('AvoidFileStream by target release', () => {
  it('drops the advice from JDK 12, where the streams have no finalizer', () => {
    expect(rules({ release: '17' })).toEqual(['UnboundedWait']);
    expect(rules({ compilerArgs: ['--release', '12'] })).toEqual(['UnboundedWait']);
  });

  it.each([{ release: '11' }, { release: '8' }, undefined])('keeps it for %o', (compiler) => {
    expect(rules(compiler)).toEqual(['AvoidFileStream', 'UnboundedWait']);
  });
});
