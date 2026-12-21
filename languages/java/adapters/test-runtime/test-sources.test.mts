import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { isAbstract, namesMainResource } from './test-sources.mts';

describe('isAbstract', () => {
  it.each([
    'public abstract class CartTest {}',
    'abstract static class CartTest {}',
    'interface CartTest {}',
    'abstract class CartTest : FunSpec()',
  ])('is true for %s', (text) => {
    expect(isAbstract(text, 'CartTest')).toBe(true);
  });

  it('is false for a concrete class and for another class of the file', () => {
    expect(isAbstract('class CartTest {}\nabstract class Base {}', 'CartTest')).toBe(false);
  });

  it('treats open and sealed Kotlin classes as bases only when asked', () => {
    const text = 'open class CartSpec : FunSpec()';

    expect([
      isAbstract(text, 'CartSpec'),
      isAbstract(text, 'CartSpec', { kotlinOpen: true }),
    ]).toEqual([false, true]);
  });
});

describe('namesMainResource', () => {
  const main = ['src/main/resources'];
  const test = ['src/test/resources'];
  const roots = (files: readonly string[]) => ({
    main,
    test,
    isFile: (file: string) => files.includes(path.posix.normalize(file)),
  });
  const CHANGELOG = 'src/main/resources/db/changelog/root.xml';
  const LOAD = 'new SchemaRunner("classpath:db/changelog/root.xml").update(db);';

  it('is true for a main resource named with a classpath prefix', () => {
    expect(namesMainResource(LOAD, roots([CHANGELOG]))).toBe(true);
  });

  it('accepts a bare path and a leading slash', () => {
    expect([
      namesMainResource('load("db/changelog/root.xml")', roots([CHANGELOG])),
      namesMainResource('load("/db/changelog/root.xml")', roots([CHANGELOG])),
      namesMainResource('load("classpath*:/db/changelog/root.xml")', roots([CHANGELOG])),
    ]).toEqual([true, true, true]);
  });

  it('is false when a test copy of the resource shadows the main one', () => {
    const shadow = 'src/test/resources/db/changelog/root.xml';
    expect(namesMainResource(LOAD, roots([CHANGELOG, shadow]))).toBe(false);
  });

  it('is false for a resource that exists in no main root', () => {
    expect(namesMainResource(LOAD, roots([]))).toBe(false);
  });

  it('ignores wildcards, parent segments and bare words', () => {
    const files = [CHANGELOG, 'src/main/resources/Cart', 'src/main/secret.yml'];
    expect([
      namesMainResource('load("classpath*:db/changelog/*.xml")', roots(files)),
      namesMainResource('load("classpath:../secret.yml")', roots(files)),
      namesMainResource('load("Cart")', roots(files)),
    ]).toEqual([false, false, false]);
  });

  it('ignores a literal that only a comment names, and a trailing slash', () => {
    expect([
      namesMainResource(
        `// new SchemaRunner("classpath:db/changelog/root.xml");`,
        roots([CHANGELOG]),
      ),
      namesMainResource(`/* load("classpath:db/changelog/root.xml") */`, roots([CHANGELOG])),
      namesMainResource('load("classpath:db/changelog/root.xml/")', roots([CHANGELOG])),
    ]).toEqual([false, false, false]);
  });

  it('accepts plus and at signs in a resource name', () => {
    expect(
      namesMainResource(
        'load("templates/mail+html@v1.ftl")',
        roots(['src/main/resources/templates/mail+html@v1.ftl']),
      ),
    ).toBe(true);
  });
});
