import { writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { temporaryRootMaker } from '../../../../core/test-support/temporary-roots.mts';
import {
  argumentFileTokens,
  languageLevel,
  lintCompatible,
  lintCompiler,
  targetRelease,
} from './javac-options.mts';

const temporary = temporaryRootMaker('nitpicker-javac-options-');

const NO_SETTINGS = { release: undefined, source: undefined, target: undefined, args: [] };

describe('lintCompatible', () => {
  it.each([
    '-Xmaxwarns',
    '-Xmaxerrs',
    '-processor',
    '-processorpath',
    '--processor-path',
    '--processor-module-path',
    '--module-path',
    '-p',
    '-d',
    '-s',
    '-h',
    '-encoding',
    '-cp',
    '-classpath',
    '--class-path',
    '-sourcepath',
    '--source-path',
  ])('drops %s and its value', (option) => {
    expect(lintCompatible(['-parameters', option, 'value', '--enable-preview'])).toEqual([
      '-parameters',
      '--enable-preview',
    ]);
  });

  it.each([
    '-Werror',
    '-nowarn',
    '-deprecation',
    '-Xdiags:verbose',
    '-XDrawDiagnostics',
    '-Xlint:all',
    '-Xdoclint:none',
    '-proc:full',
    '-implicit:class',
    '-Xplugin:ErrorProne',
    '-J-Xmx2g',
    '--processor-path=/p.jar',
    '--processor-module-path=/p',
    '--module-path=/mods',
    '--class-path=/lib.jar',
    '--source-path=/src',
  ])('drops %s', (option) => {
    expect(lintCompatible(['-parameters', option, '--enable-preview'])).toEqual([
      '-parameters',
      '--enable-preview',
    ]);
  });
});

describe('languageLevel', () => {
  it.each([
    ['the release', { ...NO_SETTINGS, release: '17', source: '11' }, ['--release', '17']],
    ['nothing when the arguments give a release', { ...NO_SETTINGS, args: ['--release=21'] }, []],
    [
      'source and target',
      { ...NO_SETTINGS, source: '1.8', target: '1.8' },
      ['-source', '1.8', '-target', '1.8'],
    ],
    [
      'what the arguments leave out',
      { ...NO_SETTINGS, source: '11', target: '11', args: ['-source', '11'] },
      ['-target', '11'],
    ],
    [
      'the compiler plug-in default when the POM sets no level',
      NO_SETTINGS,
      ['-source', '8', '-target', '8'],
    ],
    [
      'nothing for a level the arguments set with an equals sign',
      { ...NO_SETTINGS, args: ['--source=17', '--target=17'] },
      [],
    ],
  ])('passes %s', (_, compiler, expected) => {
    expect(languageLevel(compiler)).toEqual(expected);
  });
});

describe('argumentFileTokens', () => {
  it('splits an argument file as javac does, with quotes, escapes, continued lines and comments', () => {
    const text = [
      '# options',
      '-nowarn  -Xlint:none',
      '"-Aname=two words" \'-Apath=C:\\\\work\\\\out\'',
      '"-Atab=a\\tb" -Araw=a\\b',
      '"-Along=first \\',
      '    second" # a comment',
      '',
    ].join('\n');

    expect(argumentFileTokens(text)).toEqual([
      '-nowarn',
      '-Xlint:none',
      '-Aname=two words',
      String.raw`-Apath=C:\work\out`,
      '-Atab=a\tb',
      String.raw`-Araw=a\b`,
      '-Along=first second',
    ]);
  });
});

describe('targetRelease', () => {
  it.each([
    ['the release', { ...NO_SETTINGS, release: '21', target: '11' }, '21'],
    ['the release argument', { ...NO_SETTINGS, args: ['--release', '17', '-target', '11'] }, '17'],
    ['the last target argument', { ...NO_SETTINGS, args: ['-target', '11', '--target=15'] }, '15'],
    ['the target', { ...NO_SETTINGS, target: '11' }, '11'],
    ['the compiler default', NO_SETTINGS, '8'],
  ])('reads %s', (_, compiler, expected) => {
    expect(targetRelease(compiler)).toBe(expected);
  });
});

describe('lintCompiler', () => {
  it('reads an escaped at sign as one, and a last token without a line end', () => {
    const basedir = temporary();
    writeFileSync(path.join(basedir, 'options'), '-parameters "-Aname=a b"');

    expect(
      lintCompiler({ compiler: { ...NO_SETTINGS, args: ['@@name', '@options'] }, basedir }).args,
    ).toEqual(['@name', '-parameters', '-Aname=a b']);
  });
});
