import { describe, expect, it } from 'vitest';
import { scratchTrees } from '../../../../../shared/test-support/scratch-trees.mts';
import { jestTool } from '../jest/jest-launcher.mts';

const tree = scratchTrees('nitpicker-launcher-packages-');

function launch(files: Readonly<Record<string, string>>, launcher = 'craco') {
  return jestTool({ liveProjectRoot: tree(files) }, launcher);
}

describe('the package of a Jest launcher', () => {
  it.each<[string, Readonly<Record<string, string>>]>([
    ['is not installed', {}],
    ['has no binary', { 'node_modules/@craco/craco/package.json': '{ "name": "@craco/craco" }' }],
  ])('is asked for when it %s', (_name, files) => {
    expect(() => launch(files)).toThrow('but @craco/craco is not installed');
  });

  it('is asked for when the lookup finds no package file', () => {
    expect(() => jestTool({ liveProjectRoot: tree({}) }, 'craco', () => undefined)).toThrow(
      'but @craco/craco is not installed',
    );
  });

  it('does not hide another lookup failure', () => {
    expect(() => launch({ 'package.json': '{' })).toThrow('Invalid package config');
  });

  it('refuses a launcher that nitpicker does not know', () => {
    expect(() => launch({}, 'toString')).toThrow(new Error('Unknown Jest launcher: toString'));
  });
});
