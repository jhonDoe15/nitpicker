import { describe, expect, it } from 'vitest';
import { engineLevel, unsupportedArgument } from './engine-options.mts';

const NONE = { release: undefined, source: undefined, target: undefined, args: [] };

describe('engineLevel', () => {
  it('passes the release of the build, or of a --release argument', () => {
    expect(engineLevel({ ...NONE, release: '17' })).toEqual(['--release', '17']);
    expect(engineLevel({ ...NONE, args: ['--release', '11'] })).toEqual(['--release', '11']);
    expect(engineLevel({ ...NONE, args: ['--release=21'] })).toEqual(['--release', '21']);
  });

  it('passes the source level without a release, javac 8 by default', () => {
    expect(engineLevel({ ...NONE, source: '1.8', target: '1.8' })).toEqual(['--source', '8']);
    expect(engineLevel({ ...NONE, source: '11', args: ['-source', '17'] })).toEqual([
      '--source',
      '17',
    ]);
    expect(engineLevel(NONE)).toEqual(['--source', '8']);
    expect(engineLevel({ ...NONE, source: '11', args: ['-source'] })).toEqual(['--source', '11']);
  });
});

describe('unsupportedArgument', () => {
  it('accepts options that do not change what the lint compile reports', () => {
    const args = [
      '-parameters',
      '-g:source,lines',
      '-Akey=value',
      '-source',
      '17',
      '-target',
      '17',
    ];
    expect(unsupportedArgument([...args, '--release=17'])).toBeUndefined();
  });

  it('accepts how far javac goes after an error, which a build with Error Prone sets', () => {
    const afterError = '--should-stop=ifError=FLOW';
    const always = '--should-stop=ifNoError=PARSE';
    expect(unsupportedArgument([afterError])).toBeUndefined();
    expect(unsupportedArgument([afterError, always])).toBe(always);
  });

  it('names the first option the engine does not model', () => {
    expect(unsupportedArgument(['-parameters', '--enable-preview', '-source', '21'])).toBe(
      '--enable-preview',
    );
    expect(unsupportedArgument(['--add-exports', 'java.base/sun.nio=ALL-UNNAMED'])).toBe(
      '--add-exports',
    );
    expect(unsupportedArgument(['-deprecation'])).toBe('-deprecation');
  });
});
