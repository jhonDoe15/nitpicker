import { MAX_VALUE_RULE } from '../../../../catalog/rules/review-rule-names.mts';
import { describe, expect, it } from 'vitest';
import { PROJECT, useTempProjects } from '../../test-support/temp-projects.mts';
import { readMaxValueFindings } from '../max-value-sums.mts';

const projectWith = useTempProjects('nitpicker-jvm-max-names-');
const JAVA_FILE = 'src/main/java/shop/Text.java';

function lines(files: Readonly<Record<string, string>>) {
  return readMaxValueFindings(projectWith(files), { projects: [PROJECT], kotlin: false }).map(
    ({ rule, path: file, location }) => `${rule} ${file}:${String(location.line)}`,
  );
}

function java(body: string) {
  return lines({ [JAVA_FILE]: `package shop;\nclass Text {\n${body}\n}\n` });
}

describe('Java sums on a maximum-value sentinel read by name', () => {
  it('does not match an accessor or member of another object by name alone', () => {
    expect(
      lines({
        'src/main/java/shop/Limits.java':
          'package shop;\nclass Limits {\n  int size = Integer.MAX_VALUE;\n  int priority = Integer.MAX_VALUE;\n  int getPriority() { return priority; }\n}\n',
        'src/main/java/shop/Store.java': [
          'package shop;',
          'class Store {',
          '  int count(java.util.Set<String> a, java.util.Set<String> b, int[] rows) {',
          '    int open = a.size() + b.size();',
          '    return rows[open];',
          '  }',
          '  int next(Action action, int[] rows) {',
          '    return rows[after(action.getPriority())];',
          '  }',
          '  int after(int priority) {',
          '    int at = priority + 1;',
          '    return Math.min(at, 9);',
          '  }',
          '  int other(Limits limits, int[] rows) {',
          '    return rows[limits.size + 1];',
          '  }',
          '}',
          '',
        ].join('\n'),
      }),
    ).toEqual([]);
  });

  it('reports a field of the same class read through this and a text argument, and skips string joins', () => {
    expect(
      java(
        [
          '  private long limit = Long.MAX_VALUE;',
          '  long end(long offset, long[] rows) {',
          '    long last = this.limit + offset;',
          '    return Math.min(last, rows.length);',
          '  }',
          '  long keyed(java.util.Map<String, Long> m, long[] rows) {',
          '    long last = limit + m.get("k");',
          '    return Math.min(last, rows.length);',
          '  }',
          '  StringBuilder message(String host) {',
          '    return new StringBuilder("call " + host + limit);',
          '  }',
        ].join('\n'),
      ),
    ).toEqual([`${MAX_VALUE_RULE} ${JAVA_FILE}:5`, `${MAX_VALUE_RULE} ${JAVA_FILE}:9`]);
  });
});
