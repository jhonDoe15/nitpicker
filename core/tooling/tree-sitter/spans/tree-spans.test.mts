import { describe, expect, it } from 'vitest';
import { writeFiles } from '../../../diff/git/test-support/fixture-files.mts';
import { useGitFixtures } from '../../../diff/git/test-support/git-repository.mts';
import { fieldOf, textOf } from '../../../../shared/values/readers.mts';
import { requestedSpans } from './spans-request.mts';
import { treeSpans } from './tree-spans.mts';

const { temporaryRoot } = useGitFixtures();

async function spansIn(grammar: 'go' | 'kotlin', lines: readonly string[]): Promise<string[]> {
  const root = temporaryRoot('nitpicker-tree-spans-');
  const file = `source.${grammar}`;
  writeFiles(root, { [file]: `${lines.join('\n')}\n` });
  const files = ['gone', '.', '../outside', file];
  const entries = await requestedSpans({ root, files, grammar });
  return entries.map(
    (entry) =>
      `${textOf(fieldOf(entry, 'name'))} ${String(fieldOf(entry, 'start'))}-${String(fieldOf(entry, 'end'))}`,
  );
}

describe('the functions of a Go file', () => {
  it('names functions, and methods after their receiver', async () => {
    expect(
      await spansIn('go', [
        'package shop',
        'func Total() int {',
        '\treturn sum(func() int { return 1 })',
        '}',
        'func (s *Stack[T]) Push(item T) {',
        '}',
        'func (Bare) Run() {}',
        'type Runner interface { Run() }',
      ]),
    ).toEqual(['Total 2-4', 'Stack.Push 5-6', 'Bare.Run 7-7']);
  });

  it('names a function in a package variable after the variable', async () => {
    expect(
      await spansIn('go', [
        'package shop',
        'var limit = 3',
        'var handlers = map[string]func(){',
        '\t"a": func() {},',
        '}',
        'var (',
        '\tfirst, second = 2, func() {}',
        ')',
      ]),
    ).toEqual(['handlers 3-5', 'second 7-7']);
  });
});

describe('the functions of a Kotlin file', () => {
  it('names functions after their receiver and their classes', async () => {
    expect(
      await spansIn('kotlin', [
        'package shop',
        'fun total(price: Int): Int = price',
        'fun String.trimmed() {',
        '}',
        'class Cart {',
        '  @Test',
        '  fun `adds a price`() {',
        '    run { 1 }',
        '  }',
        '  companion object {',
        '    fun of() = Cart()',
        '  }',
        '  class Line {',
        '    fun price() = 1',
        '  }',
        '}',
        'enum class Size {',
        '  SMALL {',
        '    override fun width() = 1',
        '  };',
        '  open fun width() = 0',
        '}',
      ]),
    ).toEqual([
      'total 2-2',
      'String.trimmed 3-4',
      'Cart.adds a price 6-9',
      'Cart.Companion.of 11-11',
      'Cart.Line.price 14-14',
      'Size.SMALL.width 19-19',
      'Size.width 21-21',
    ]);
  });

  it('names constructors, init blocks and the functions of properties', async () => {
    expect(
      await spansIn('kotlin', [
        'class Cart(val size: Int) {',
        '  init {',
        '    println(size)',
        '  }',
        '  constructor() : this(1) {',
        '    println(2)',
        '  }',
        '  val plain = 1',
        '  var total: Int = 0',
        '    get() {',
        '      return field',
        '    }',
        '    set(value) {',
        '      field = value',
        '    }',
        '  val rates by lazy {',
        '    listOf(1)',
        '  }',
        '  val <T> List<T>.second: T',
        '    get() = this[1]',
        '  var open = true',
        '    private set',
        '  val (low, high) = run { 1 to 2 }',
        '  private val listener = object : Listener {',
        '    override fun changed() = Unit',
        '  }',
        '}',
      ]),
    ).toEqual([
      'Cart.<init> 2-4',
      'Cart.Cart 5-7',
      'Cart.total.get 10-12',
      'Cart.total.set 13-15',
      'Cart.rates 16-18',
      'Cart.List<T>.second.get 20-20',
      'Cart.low, high 23-23',
      'Cart.listener 24-26',
    ]);
  });
});

describe('Kotlin code the grammar cannot read', () => {
  it('names the functions before it and gives no wrong name', async () => {
    expect(
      await spansIn('kotlin', [
        'fun before() {',
        '}',
        'fun guarded(x: Any) {',
        '  when (x) {',
        '    is String if x.isEmpty() -> 1',
        '    else -> 2',
        '  }',
        '}',
        'fun after() {',
        '}',
      ]),
    ).toEqual(['before 1-2']);
  });
});

describe('treeSpans', () => {
  it('reads the functions in a process of its own', () => {
    const root = temporaryRoot('nitpicker-tree-spans-');
    writeFiles(root, { 'cart.kt': 'fun total() = 1\n' });

    expect(treeSpans('kotlin')({ root, files: ['cart.kt'], environment: {} })).toEqual([
      { file: 'cart.kt', name: 'total', start: 1, end: 1 },
    ]);
  });
});
