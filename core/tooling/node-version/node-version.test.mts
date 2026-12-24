import { describe, expect, it } from 'vitest';
import {
  bunMessage,
  minimumNodeVersion,
  unloadableNodeMessage,
  unsupportedNodeMessage,
} from './node-version.mts';

describe('unsupportedNodeMessage', () => {
  it.each([
    ['22.14.0', '>=22.14'],
    ['22.14.1', '>=22.14'],
    ['22.20.0', '>=22.14'],
    ['24.0.0', '>=22.14'],
    ['v22.14.0', '>= 22.14'],
    ['20.18.0', '^22.14'],
    ['23.0.0-pre', '>=22.14'],
  ])('accepts Node.js %s for engines %s', (version, range) => {
    expect(unsupportedNodeMessage(version, range)).toBeUndefined();
  });

  it.each([
    ['22.13.9', '>=22.14', '22.13.9'],
    ['20.18.0', '>=22.14', '20.18.0'],
    ['v18.20.4', '>=22.14', '18.20.4'],
  ])('rejects Node.js %s for engines %s', (version, range, shown) => {
    expect(unsupportedNodeMessage(version, range)).toBe(
      `nitpicker needs Node.js 22.14 or newer, and this is Node.js ${shown}. Install a newer Node.js (for example with nvm install 22).`,
    );
  });
});

describe('bunMessage', () => {
  it('refuses Bun and nothing else', () => {
    expect([bunMessage('1.4.2', '>=22.14'), bunMessage(undefined, '>=22.14')]).toEqual([
      "nitpicker does not run on Bun 1.4.2. Run it with Node.js 22.14 or newer (for example npx nitpicker); installing your project's packages with Bun is supported.",
      undefined,
    ]);
  });
});

describe('minimumNodeVersion', () => {
  it('reads the floor of a >= range and nothing else', () => {
    expect([minimumNodeVersion('>=22.14'), minimumNodeVersion('^22.14')]).toEqual([
      '22.14',
      undefined,
    ]);
  });
});

describe('unloadableNodeMessage', () => {
  it('names the Node.js version and the load error', () => {
    const error = new SyntaxError(
      "The requested module 'node:module' does not provide an export named 'findPackageJSON'",
    );

    expect(unloadableNodeMessage('23.1.0', '>=22.14', error)).toBe(
      "nitpicker could not load on Node.js 23.1.0: The requested module 'node:module' does not provide an export named 'findPackageJSON'. Use an LTS release of Node.js 22.14 or newer.",
    );
  });
});

describe('a range that is not a floor', () => {
  it('is quoted as it is written, and rejects no version', () => {
    expect([
      unsupportedNodeMessage('1.0.0', '^22.14'),
      bunMessage('1.4.2', '^22.14'),
      unloadableNodeMessage('v23.1.0', '^22.14', new Error('broken')),
    ]).toEqual([
      undefined,
      "nitpicker does not run on Bun 1.4.2. Run it with Node.js ^22.14 or newer (for example npx nitpicker); installing your project's packages with Bun is supported.",
      'nitpicker could not load on Node.js 23.1.0: broken. Use an LTS release of Node.js ^22.14 or newer.',
    ]);
  });
});
