import { mkdirSync, mkdtempSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { classFile, sourceFileOf, sourceLocator } from './source-locator.mts';

let root = '';

function source(file: string, text: string): void {
  mkdirSync(path.dirname(path.join(root, file)), { recursive: true });
  writeFileSync(path.join(root, file), text);
}

beforeEach(() => {
  root = mkdtempSync(path.join(tmpdir(), 'nitpicker-source-locator-'));
});

afterEach(() => {
  rmSync(root, { recursive: true, force: true });
});

describe('sourceLocator', () => {
  it('finds a file in the folder of its package before one that only declares it', () => {
    source('src/other/App.java', 'package demo.app;');
    source('src/demo/app/App.java', 'package demo.app;');

    expect(sourceLocator(root, ['src'])('demo/app', 'App.java')).toBe('src/demo/app/App.java');
  });

  it.each(['App.java', 'App.kt'])('finds %s by the package it declares', (name) => {
    source(`tools/first/${name}`, 'package demo.other;');
    source(`tools/second/${name}`, '// a note\npackage demo.app;');
    const locate = sourceLocator(root, ['missing', 'tools']);

    expect(locate('demo/app', name)).toBe(`tools/second/${name}`);
    expect(locate('demo/other', name)).toBe(`tools/first/${name}`);
    expect(locate('demo/none', name)).toBeUndefined();
    expect(locate('demo/app', `My${name}`)).toBeUndefined();
  });

  it('finds a file without a package outside the source root folder itself', () => {
    source('tools/deep/Main.java', 'class Main {}');

    expect(sourceLocator(root, ['tools'])('', 'Main.java')).toBe('tools/deep/Main.java');
  });

  it('reads the declaration and not a comment that looks like one', () => {
    source('tools/App.java', '/*\npackage demo.old;\n*/ package demo.app;');
    const locate = sourceLocator(root, ['tools']);

    expect(locate('demo/app', 'App.java')).toBe('tools/App.java');
    expect(locate('demo/old', 'App.java')).toBeUndefined();
  });

  it('reads the package of a file that is not UTF-8', () => {
    source('tools/App.java', '');
    writeFileSync(
      path.join(root, 'tools/App.java'),
      Buffer.from('// Andr\u00E9\npackage demo.app;', 'latin1'),
    );

    expect(sourceLocator(root, ['tools'])('demo/app', 'App.java')).toBe('tools/App.java');
  });

  it('does not shorten a package name that is not UTF-8', () => {
    source('tools/App.java', '');
    writeFileSync(
      path.join(root, 'tools/App.java'),
      Buffer.from('package demo.caf\u00E9;', 'latin1'),
    );

    expect(sourceLocator(root, ['tools'])('demo/caf', 'App.java')).toBeUndefined();
  });

  it('passes over a folder, a dead link and a root that is a file', () => {
    source('tools/first/App.java/note.txt', '');
    source('tools/second/other.txt', '');
    symlinkSync(path.join(root, 'gone'), path.join(root, 'tools/second/App.java'));
    source('tools/third/App.java', 'package demo.app;');
    source('notes', '');

    expect(sourceLocator(root, ['notes', 'tools'])('demo/app', 'App.java')).toBe(
      'tools/third/App.java',
    );
  });

  it('does not look for other kinds of files by their text', () => {
    source('tools/App.groovy', 'package demo.app');

    expect(sourceLocator(root, ['tools'])('demo/app', 'App.groovy')).toBeUndefined();
  });

  it('gives a nested class the file of its outer class', () => {
    source('tools/App.java', 'package demo.app;');
    const locate = sourceLocator(root, ['tools']);

    expect(sourceFileOf(locate, 'demo.app.App$Inner', undefined)).toBe('tools/App.java');
  });

  it.each(['', '.'])(
    'looks in the whole module for the root "%s", without build output',
    (folder) => {
      source('.gitignore', 'build/');
      source('build/copies/App.java', 'package demo.app;');
      source('tools/App.java', 'package demo.app;');
      const locate = sourceLocator(root, [folder]);

      expect(locate('demo/app', 'App.java')).toBe('tools/App.java');
      expect(locate('tools', 'App.java')).toBe('tools/App.java');
    },
  );
});

describe('sourceLocator with the build output of a module', () => {
  it('finds the written file before a generated copy, and the copy when there is no other', () => {
    source('module/build/generated/App.java', 'package demo.app;');
    source('module/target/generated/Made.java', 'package demo.app;');
    source('src/odd/App.java', 'package demo.app;');
    const locate = sourceLocator(root, ['']);

    expect(locate('demo/app', 'App.java')).toBe('src/odd/App.java');
    expect(locate('demo/app', 'Made.java')).toBe('module/target/generated/Made.java');
  });
});

describe('classFile', () => {
  it('names the file that declares a class, or the one it would have in the first root', () => {
    source('tools/App.java', 'package demo.app;');
    source('tools/Main.java', 'class Main {}');
    const sourceRoots = ['src', 'tools'];
    const roots = { locate: sourceLocator(root, sourceRoots), sourceRoots };

    expect(['demo.app.App', 'Main', 'demo.app.Gone'].map((name) => classFile(name, roots))).toEqual(
      ['tools/App.java', 'tools/Main.java', 'src/demo/app/Gone.java'],
    );
    expect(classFile('demo.Gone', { ...roots, sourceRoots: [] })).toBe('demo/Gone.java');
  });
});
