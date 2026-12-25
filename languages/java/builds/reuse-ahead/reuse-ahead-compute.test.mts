import { EventEmitter } from 'node:events';
import { describe, expect, it } from 'vitest';
import { plainWarningsOf } from './reuse-ahead-compute.mts';

describe('the warnings a computing process hands back', () => {
  it('are the ones nitpicker gives, without those of Node itself', () => {
    const source = new EventEmitter();
    const warnings = plainWarningsOf(source);

    source.emit('warning', Object.assign(new Error('jscpd fell back'), { name: 'Warning' }));
    source.emit('warning', Object.assign(new Error('old API'), { name: 'DeprecationWarning' }));

    expect(warnings).toEqual(['jscpd fell back']);
  });
});
