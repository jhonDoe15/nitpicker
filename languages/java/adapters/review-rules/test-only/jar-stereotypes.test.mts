import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { writeFiles } from '../../../../../core/diff/git/test-support/fixture-files.mts';
import { annotatedClass } from '../../../builds/jar-annotations/test-support/annotated-class.mts';
import { writeJar } from '../../spring/unbound-keys/test-support/metadata-jar.mts';
import { module, source, summary } from '../test-support/test-only-modules.mts';
import { readTestOnlyClassFindings } from './test-only-classes.mts';

const COMPONENT = 'org/springframework/stereotype/Component';
const roots: string[] = [];

function scratch(files: Readonly<Record<string, string>>): string {
  const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-jar-stereotypes-'));
  roots.push(root);
  writeFiles(root, files);
  return root;
}

function library(root: string, stereotypes: Readonly<Record<string, readonly string[]>>): string {
  const file = path.join(root, 'dgs.jar');
  writeJar(
    file,
    Object.fromEntries(
      Object.entries(stereotypes).map(([name, metas]) => [
        `${name}.class`,
        annotatedClass({
          name,
          annotationType: true,
          onClass: metas.map((type) => ({ type })),
        }),
      ]),
    ),
  );
  return file;
}

afterEach(() => {
  for (const root of roots.splice(0)) {
    rmSync(root, { recursive: true, force: true });
  }
});

function findingsFor(stereotypes: Readonly<Record<string, readonly string[]>>): string[] {
  const root = scratch({
    'src/main/java/shop/ItemFetcher.java': source('ItemFetcher'),
    'src/main/java/shop/Dead.java': source('Dead'),
  });
  return summary(
    readTestOnlyClassFindings(root, {
      unseenModules: false,
      projects: [
        module(root, '', {
          classes: ['shop.ItemFetcher', 'shop.Dead'],
          main: [['shop.ItemFetcher', 'com.netflix.graphql.dgs.DgsComponent']],
          tests: [
            ['shop.ItemFetcherTest', 'shop.ItemFetcher'],
            ['shop.DeadTest', 'shop.Dead'],
          ],
          classpath: [library(root, stereotypes)],
        }),
      ],
    }),
  );
}

describe('test-only classes with stereotypes from class path jars', () => {
  it('treats a class carrying an annotation that a jar meta-annotates with a component stereotype as wired', () => {
    expect(findingsFor({ 'com/netflix/graphql/dgs/DgsComponent': [COMPONENT] })).toEqual([
      'src/main/java/shop/Dead.java:3 class:shop.Dead',
    ]);
  });

  it('follows meta-annotations through several jar annotations', () => {
    expect(
      findingsFor({
        'com/netflix/graphql/dgs/DgsComponent': ['com/lib/Base'],
        'com/lib/Base': [COMPONENT],
      }),
    ).toEqual(['src/main/java/shop/Dead.java:3 class:shop.Dead']);
  });

  it('keeps reporting a class whose annotation is not a discovery stereotype', () => {
    expect(
      findingsFor({ 'com/netflix/graphql/dgs/DgsComponent': ['java/lang/Deprecated'] }),
    ).toEqual([
      'src/main/java/shop/Dead.java:3 class:shop.Dead',
      'src/main/java/shop/ItemFetcher.java:3 class:shop.ItemFetcher',
    ]);
  });
});
