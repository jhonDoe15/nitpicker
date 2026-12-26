import { describe, expect, it } from 'vitest';
import { javaRecipes } from '../../../../fix/recipes/extract/test-support/in-process/java-recipe.mts';

const { javaExtractInProcess: recipe } = await javaRecipes();

const PATH = 'A.java';

function planned(text: string) {
  const { fixes, notes = [] } = recipe.plan({
    files: [{ path: PATH, text }],
    projectRoot: '/nonexistent',
  });
  return { fixes: fixes.flatMap((fix) => fix.edits.map((edit) => edit)), notes };
}

function left(line: number, reason: string): string[] {
  return [`--fix left ${PATH}:${String(line)} near-duplicate: ${reason}`];
}

function flat(name: string, label: string): string {
  return `String ${name}(java.util.List<String> items) {
StringBuilder out = new StringBuilder();
for (String item : items) { if (item.length() > 3) { out.append(item); } }
return out.length() > 0 ? "${label}" : out.toString();
}
`;
}

function thrown(name: string, type: string): string {
  return `    String ${name}(java.util.List<String> items) {
        ${type} made = new ${type}();
        try {
            for (String item : items) {
                made.note(item);
            }
            return made.toString();
        } catch (${type} failure) {
            return failure.getMessage();
        }
    }
`;
}

function counted(name: string, type: string): string {
  return `    int ${name}(java.util.List<?> items) {
        java.util.List<${type}> seen = new java.util.ArrayList<>();
        for (Object item : items) {
            if (item != null) {
                seen.add(null);
            }
        }
        return seen.size() * 2 + items.size();
    }
`;
}

const FLAT = `${flat('a', 'x')}\n${flat('b', 'y')}`;

describe('two copies in one class', () => {
  it('indents the shared method by four spaces when the class indents nothing', () => {
    const helper = planned(`class A {\n${FLAT}}\n`).fixes.at(-1);

    expect(helper?.type === 'replace' ? helper.text.split('\n').slice(0, 4) : []).toEqual([
      '',
      '',
      'private static String sharedA(java.util.List<String> items, String value) {',
      'StringBuilder out = new StringBuilder();',
    ]);
  });

  it('stay when every name for the parameter is taken', () => {
    const numbered = Array.from({ length: 98 }, (_, index) => `valueValue${String(index + 2)}`);
    const fields = ['value', 'valueValue', ...numbered].map((name) => `int ${name};`);

    expect(planned(`class A {\n${fields.join('\n')}\n${FLAT}}\n`)).toEqual({
      fixes: [],
      notes: left(108, 'the name of the shared function would collide'),
    });
  });

  it('stay when a type is both thrown and used otherwise', () => {
    const text = `class A {\n${thrown('a', 'First')}\n${thrown('b', 'Second')}}\n`;

    expect(planned(text)).toEqual({
      fixes: [],
      notes: left(14, 'a differing type is used as an exception type and elsewhere'),
    });
  });

  it('stay when a removed import clashes with two qualified names', () => {
    const imports = 'import java.sql.Time;\nimport java.sql.Timestamp;\n';
    const fields = '    other.Time one;\n    third.Time two;\n';
    const copies = `${counted('a', 'Time')}\n${counted('b', 'Timestamp')}`;

    expect(planned(`${imports}\nclass A {\n${fields}${copies}}\n`)).toEqual({
      fixes: [],
      notes: left(17, 'the file uses Time from a package that clashes with the removed import'),
    });
  });
});
