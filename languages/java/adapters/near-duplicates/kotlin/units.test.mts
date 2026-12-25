import { beforeAll, describe, expect, it } from 'vitest';
import type { ShapeNode, Unit } from '../jvm-types.mts';
import { findNearDuplicates } from '../../../../../shared/near-duplicates/engine.mts';
import type { NearFinding } from '../test-support/engine-views.mts';
import { jvmGrammars, kotlinParser, type JvmParser } from '../test-support/parse-jvm.mts';
import { holes, shapeNodesOf } from '../test-support/shape-views.mts';
import { present } from '../tree/nodes.mts';
import { boundNames } from './names.mts';
import { KOTLIN_COPIES, KOTLIN_FORMS } from './test-support/kotlin-sources.mts';

const parsers: JvmParser[] = [];

beforeAll(async () => {
  parsers.push(await kotlinParser());
});

function unitsOf(text: string, file: string): Unit[] {
  return present(parsers[0])(text, file);
}

function findingFor(name: string): NearFinding {
  return present(
    findNearDuplicates(unitsOf(KOTLIN_COPIES, 'Prices.kt')).find(({ units }) =>
      units.some((unit) => unit.includes(`.${name}(`)),
    ),
  );
}

function namesIn(tree: ShapeNode): string[] {
  return [
    ...new Set(
      shapeNodesOf(tree)
        .filter((node) => node.kind === 'name')
        .map(({ value }) => present(value)),
    ),
  ].toSorted((left, right) => left.localeCompare(right));
}

function pairOf(head: string, other: string): string {
  const body = (end: string): string =>
    `{\n  val total = first + second.size\n  val doubled = total * 2\n  log("start", doubled)\n` +
    `  store(second)\n  log("${end}", total)\n  audit(doubled, total)\n}\n`;
  return `fun one(${head}) ${body('end')}\nfun two(${other}) ${body('done')}`;
}

describe('Kotlin parameter modifiers', () => {
  const plain = 'second: Int, first: Int';

  it('finds no copy where only one function takes a vararg', () => {
    const units = unitsOf(pairOf(`vararg ${plain}`, plain), 'A.kt');

    expect(findNearDuplicates(units)).toEqual([]);
  });

  it('finds the copy where both do', () => {
    const units = unitsOf(pairOf(`vararg ${plain}`, `vararg ${plain}`), 'A.kt');

    expect(findNearDuplicates(units)).toHaveLength(1);
  });
});

describe('Kotlin trees for near-duplicate detection', () => {
  it('reports a copied function calling a different helper as parameterizable', () => {
    const finding = findingFor('sumWeights');

    expect(finding.verdict).toBe('parameterizable');
    expect(finding.units).toEqual([
      'Prices.kt#Prices.sumWeights(List<Item>)',
      'Prices.kt#Prices.addWeights(List<Item>)',
    ]);
    expect(holes(finding)).toEqual([['value', 'normalize', 'round']]);
  });

  it('reads string templates, lambdas and imported aliases', () => {
    const finding = findingFor('save');
    const unit = present(
      unitsOf(KOTLIN_COPIES, 'Prices.kt').find(({ name }) => name.includes('.save(')),
    );

    expect(holes(finding)).toEqual([['value', 'saved ', 'stored ']]);
    expect(namesIn(unit.tree)).toEqual([
      'a.b.Store',
      'it',
      'row',
      'rows',
      'shop.Prices#log',
      'unique',
      'valid',
    ]);
  });

  it('reads a type written with its package as the imported one', () => {
    const imported = 'import java.util.Objects\nfun f(a: Any) = Objects.hash(a)\n';
    const written = 'fun f(a: Any) = java.util.Objects.hash(a)\n';
    const own = 'fun f(java: Shop) = java.util.Objects.hash(java)\n';
    const field = 'fun f(a: Any) = this.shop.Objects.hash(a)\n';
    const [first, second, third, fourth] = [imported, written, own, field].map((text) =>
      namesIn(present(unitsOf(text, 'A.kt')[0]).tree),
    );

    expect(first).toEqual(['a', 'java.util.Objects']);
    expect(second).toEqual(first);
    expect(third).toEqual(['java']);
    expect(fourth).toEqual(['a']);
  });

  it('reports a type-only difference as type parameters', () => {
    expect(holes(findingFor('maxFloat'))).toEqual([
      ['type', 'Double', 'Float'],
      ['type', 'Array<Double>', 'Array<Float>'],
    ]);
  });

  it('names constructors, accessors, lambda properties, companions and extensions', () => {
    const units = unitsOf(KOTLIN_FORMS, 'Box.kt');

    expect(units.map(({ id, start, end }) => [id, start, end])).toEqual([
      ['Box.kt#Box.<init>(String)', 5, 7],
      ['Box.kt#Box.get doubled', 10, 10],
      ['Box.kt#Box.set label', 13, 15],
      ['Box.kt#Box.onClose', 17, 17],
      ['Box.kt#Box.Companion.of(Int)', 20, 20],
      ['Box.kt#Box.load(String,Int)', 23, 23],
      ['Box.kt#Box.load(java.nio.file.Path)', 24, 24],
      ['Box.kt#String.shout()', 28, 28],
    ]);
  });

  it('names a function whose parameter is typed dynamic', () => {
    const source = 'fun decode(buffer: Buffer, options: dynamic): String {\n  return ""\n}\n';

    expect(unitsOf(source, 'A.kt').map(({ name }) => name)).toEqual(['decode(Buffer,dynamic)']);
  });

  it('reads identifiers named like Object members as plain names', () => {
    const source =
      'class A {\n  fun f(constructor: Int, toString: Int) = constructor + toString\n}\n';
    const unit = present(unitsOf(source, 'A.kt').at(0));

    expect(namesIn(unit.tree)).toEqual(['constructor', 'toString']);
  });

  it('skips a declaration the grammar cannot parse', () => {
    const units = unitsOf('class A {\n  fun ok() { run() }\n  fun broken() { val = }\n}\n', 'A.kt');

    expect(units.map(({ name }) => name)).toEqual(['A.ok()']);
  });
});

describe('the names a Kotlin unit binds', () => {
  it('takes no name from a setter without a parameter', async () => {
    const { parser } = (await jvmGrammars()).kotlin;
    const source = 'class A {\n  var x = 0\n    private set\n  var y = 0\n    set(value) {}\n}\n';
    const tree = present(parser.parse(source));

    expect([...boundNames(tree.rootNode)]).toEqual(['it', 'field', 'x', 'y', 'value']);
  });
});
