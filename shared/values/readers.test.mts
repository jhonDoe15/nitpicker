import { describe, expect, it } from 'vitest';
import { asError, moduleExporting } from './readers.mts';

type Loaded = { readonly run: () => void };

describe('a module loaded for one export', () => {
  it('is returned when it has the function', () => {
    const loaded = { run: () => undefined };

    expect(moduleExporting<Loaded>(loaded, 'run', 'no run')).toBe(loaded);
  });

  it.each([undefined, {}, { run: 'text' }])('is refused when it is %j', (loaded) => {
    expect(() => moduleExporting<Loaded>(loaded, 'run', 'no run')).toThrow(new TypeError('no run'));
  });
});

describe('asError', () => {
  it('keeps an error and wraps anything else', () => {
    const problem = new RangeError('far');

    expect(asError(problem)).toBe(problem);
    expect(asError('far')).toEqual(new Error('far'));
  });
});
