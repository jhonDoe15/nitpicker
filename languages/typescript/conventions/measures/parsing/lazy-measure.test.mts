import { pathToFileURL } from 'node:url';
import { describe, expect, it } from 'vitest';
import { detectedFor, measureOf } from '../test-support/convention-lookup.mts';
import { estreeFrom, programOf } from './estree-program.mts';
import { lazyMeasure } from './lazy-measure.mts';

describe('a parser or measure that is not what it should be', () => {
  it('refuses a module without the measure', () => {
    const url = pathToFileURL(`${import.meta.dirname}/lazy-measure.mts`);

    expect(() => lazyMeasure(url, 'nope')('', 'a.ts')).toThrow(
      /does not export the measure nope$/u,
    );
  });

  it('refuses an estree package without a parser', () => {
    expect(() => estreeFrom(() => ({}))).toThrow(
      new TypeError('@typescript-eslint/typescript-estree does not export a parser'),
    );
  });

  it('refuses a parser that returns no program', () => {
    const estree = { parser: { parse: () => ({}) }, visitorKeys: {} };

    expect(() => programOf(estree, { text: '', file: 'a.ts' })).toThrow(
      new TypeError('the parser returned no program'),
    );
  });
});

describe('asking for a convention that does not exist', () => {
  it('fails for a detection and for a measure', () => {
    expect(() => measureOf([], 'none')).toThrow(new Error('No convention none'));
    expect(() => detectedFor({ definitions: [], source: undefined }, 'none')).toThrow(
      new Error('No detection for none'),
    );
  });
});
