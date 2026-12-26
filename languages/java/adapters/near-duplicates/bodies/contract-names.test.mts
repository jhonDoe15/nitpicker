import { describe, expect, it } from 'vitest';
import { useReportedSymbols } from '../tree/test-support/reported-symbols.mts';

const reportedSymbols = useReportedSymbols();

type Body = (owner: string, field: string) => string;

function reportedJava(body: Body): (string | undefined)[] {
  function classOf(owner: string, field: string): string {
    return `package demo;
final class ${owner} {
  private String ${field};

  public boolean equals(Object o) {
    audit.record("compared", o, clock.now());
    if (this == o) { return true; }
    if (o == null || getClass() != o.getClass()) { return false; }
    ${body(owner, field)}
  }
}
`;
  }
  return reportedSymbols({
    'src/demo/Build.java': classOf('Build', 'assignment'),
    'src/demo/Wrapper.java': classOf('Wrapper', 'process'),
  });
}

function reportedKotlin(body: Body): (string | undefined)[] {
  function classOf(owner: string, field: string): string {
    return `package demo
class ${owner}(private val ${field}: String) {
  override fun equals(other: Any?): Boolean {
    audit.record("compared", other, clock.now())
    if (this === other) return true
    if (javaClass != other?.javaClass) return false
    ${body(owner, field)}
  }
}
`;
  }
  return reportedSymbols({
    'src/demo/Build.kt': classOf('Build', 'assignment'),
    'src/demo/Wrapper.kt': classOf('Wrapper', 'process'),
  });
}

describe('equals methods with other logic that differ only in names of their class', () => {
  it.each<[string, Body]>([
    [
      'fields read through this',
      (owner, field) =>
        `${owner} that = (${owner}) o;\n    return this.${field}.equals(that.${field});`,
    ],
    [
      'a cast without a local',
      (owner, field) => `return ${field}.equals(((${owner}) o).${field});`,
    ],
  ])('stay silent in Java with %s', (_name, body) => {
    expect(reportedJava(body)).toEqual([]);
  });

  it('stay silent in Kotlin with a safe cast that has a way out', () => {
    expect(
      reportedKotlin(
        (owner, field) =>
          `val that = other as? ${owner} ?: return false\n    return ${field} == that.${field}`,
      ),
    ).toEqual([]);
  });

  it('are reported when the argument is cast to another type', () => {
    expect(reportedJava((_owner, field) => `return ${field}.equals(((Job) o).${field});`)).toEqual([
      'Wrapper.equals(Object)',
    ]);
  });

  it('are reported when the local falls back on something else than a cast', () => {
    expect(
      reportedKotlin(
        (_owner, field) =>
          `val that = jobs.find(other) ?: return false\n    return ${field} == that.${field}`,
      ),
    ).toEqual(['Wrapper.equals(Any?)']);
  });
});
