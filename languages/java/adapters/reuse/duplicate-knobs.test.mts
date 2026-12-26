import { describe, expect, it } from 'vitest';
import { createReuseProjects, JAVA_ROOT, SINGLE_PROJECT } from './test-support/reuse-projects.mts';
import { readJvmReuse } from './test-support/whole-reuse.mts';

const { project } = createReuseProjects();

function source(packageName: string, name: string, declaration: string): string {
  return `package ${packageName};

public class ${name} {
  ${declaration}
  public Object read() { return VALUE; }
}
`;
}

function reported(declaration: string): string[] {
  const root = project({
    [`${JAVA_ROOT}/shop/a/SourceA.java`]: source('shop.a', 'SourceA', declaration),
    [`${JAVA_ROOT}/shop/b/SourceB.java`]: source('shop.b', 'SourceB', declaration),
  });
  return readJvmReuse(root, { projects: SINGLE_PROJECT })
    .findings.filter(({ rule }) => rule === 'duplicate-definition')
    .map(({ identity = '' }) => identity);
}

const BOTH = ['duplicate:SourceA.VALUE', 'duplicate:SourceB.VALUE'];

describe('duplicate-definition on Java tuning knobs', () => {
  it.each([
    'static final int VALUE = 1_000;',
    'static final long VALUE = 500L;',
    'static final double VALUE = -0.75;',
  ])('leaves a small package-private number alone: %s', (declaration) => {
    expect(reported(declaration)).toEqual([]);
  });

  it.each([
    'public static final int VALUE = 1000;',
    'protected static final int VALUE = 1000;',
    'static final long VALUE = 86_400_000L;',
    'static final int VALUE = 0x7F00;',
    'static final String VALUE = "orders";',
  ])('still reports %s', (declaration) => {
    expect(reported(declaration)).toEqual(BOTH);
  });
});

describe('duplicate-definition on Kotlin tuning knobs', () => {
  function kotlin(declaration: string): string[] {
    const root = project({
      'src/main/kotlin/shop/a/SourceA.kt': `package shop.a\n\nobject SourceA {\n  ${declaration}\n  fun read() = VALUE\n}\n`,
      'src/main/kotlin/shop/b/SourceB.kt': `package shop.b\n\nobject SourceB {\n  ${declaration}\n  fun read() = VALUE\n}\n`,
    });
    return readJvmReuse(root, { projects: SINGLE_PROJECT, kotlin: true })
      .findings.filter(({ rule }) => rule === 'duplicate-definition')
      .map(({ identity = '' }) => identity);
  }

  it('leaves a small internal constant alone', () => {
    expect(kotlin('internal const val VALUE = 1_000')).toEqual([]);
  });

  it.each(['const val VALUE = 1000', 'internal const val VALUE = 86_400_000L'])(
    'still reports %s',
    (declaration) => {
      expect(kotlin(declaration)).toEqual(BOTH);
    },
  );
});
