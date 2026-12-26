import { EventEmitter } from 'node:events';
import { describe, expect, it } from 'vitest';
import { computeAheadPart, plainWarningsOf } from './reuse-ahead-compute.mts';
import { reusePolicy } from './reuse-request.mts';

describe('a part computed ahead', () => {
  it('is refused when no part has its name', () => {
    expect(() => computeAheadPart(JSON.stringify({ part: 'unknown', inputs: {} }))).toThrow(
      'unknown is not a part computed after the build',
    );
  });
});

describe('the policy of the reuse facts', () => {
  it('names generated sources only when they are analyzed', () => {
    expect(reusePolicy({ analyzeGeneratedSources: true })).toHaveProperty(
      'analyzeGeneratedSources',
      true,
    );
    expect(reusePolicy({})).not.toHaveProperty('analyzeGeneratedSources');
  });
});

describe('the warnings a computing process hands back', () => {
  it('are the ones nitpicker gives, without those of Node itself', () => {
    const source = new EventEmitter();
    const warnings = plainWarningsOf(source);

    source.emit('warning', Object.assign(new Error('jscpd fell back'), { name: 'Warning' }));
    source.emit('warning', Object.assign(new Error('old API'), { name: 'DeprecationWarning' }));

    expect(warnings).toEqual(['jscpd fell back']);
  });
});
