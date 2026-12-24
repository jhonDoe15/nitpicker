import { describe, expect, it } from 'vitest';
import { moduleExporting } from './readers.mts';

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
