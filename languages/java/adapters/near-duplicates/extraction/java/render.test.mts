import { beforeAll, describe, expect, it } from 'vitest';
import type { Node } from 'web-tree-sitter';
import type { NamedValueHole } from '../../extract-types.mts';
import { bodyEdit, extrasFor, helperText } from '../../extract/render.mts';
import { descendants } from '../../extract/syntax.mts';
import { present } from '../../tree/nodes.mts';
import { javaTree, methodsIn, type JavaTree } from './test-support/java-tree.mts';

const trees: JavaTree[] = [];

beforeAll(async () => {
  trees.push(await javaTree());
});

function method(text: string): Node {
  return present(methodsIn(present(trees[0])(text))[0]);
}

function helper(text: string, holes: readonly NamedValueHole[] = []): string {
  return helperText({
    method: method(text),
    holes,
    typeHoles: [],
    name: 'shared',
    isStatic: false,
    indent: '',
  });
}

describe('rendering the shared Java method', () => {
  it('breaks a long parameter list of a method at the left margin by two steps', () => {
    const names = ['firstLongParameterName', 'secondLongParameterName', 'thirdLongParameterName'];
    const parameters = [...names, 'fourthLongParameterName'].map((name) => `String ${name}`);
    expect(helper(`class A {\nvoid f(${parameters.join(', ')}) {}\n}`)).toMatchInlineSnapshot(`
      "private void shared(
              String firstLongParameterName,
              String secondLongParameterName,
              String thirdLongParameterName,
              String fourthLongParameterName) {}"
    `);
  });

  it('keeps the SuppressWarnings annotation of the method', () => {
    const text = 'class A {\n  @Deprecated @SuppressWarnings("unused") void f() {}\n}';
    expect(helper(text)).toBe('@SuppressWarnings("unused") private void shared() {}');
  });

  it('passes a differing condition as a boolean supplier', () => {
    const node = method('class A { void f() { if (open()) { g(); } } }');
    const condition = present(descendants(node).find(({ text }) => text === 'open()'));
    const hole: NamedValueHole = {
      key: 'open',
      pairKey: 'open',
      type: 'boolean',
      kind: 'deferred',
      name: 'value',
      occurrences: [{ a: condition, b: condition }],
    };
    const [extra] = extrasFor({ holes: [hole], typeHoles: [] });
    expect([present(extra).declaration, present(extra).argument(0)]).toEqual([
      'java.util.function.BooleanSupplier value',
      '() -> open()',
    ]);
  });

  it('indents the call one step into an empty body', () => {
    const text = 'class A {\n    void f() {}\n}';
    const edit = bodyEdit({
      method: method(text),
      side: 0,
      name: 'shared',
      text,
      extras: [],
    });
    expect(edit.text).toBe('{\n        shared();\n    }');
  });
});
