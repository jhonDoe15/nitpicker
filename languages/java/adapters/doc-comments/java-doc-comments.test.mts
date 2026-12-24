import { describe, expect, it } from 'vitest';
import { javaDocComments as untypedJavaDocComments } from './java-doc-comments.mts';

const javaDocComments: (source: string) => {
  line: number;
  qualifier: string;
  lines: readonly string[];
  detailed: unknown;
  kind?: string | undefined;
}[] = untypedJavaDocComments;

function declared(source: string) {
  return javaDocComments(source).map(({ line, qualifier }) => [line, qualifier]);
}

const ORDERS = [
  'package shop;',
  '',
  '/** Keeps the open orders. */',
  '@Entity',
  'public final class Orders<T extends Order> implements Iterable<T> {',
  '  /** Cents. */',
  '  private static final int TOTAL = 0, OTHER = 1;',
  '  /** Built empty. */',
  '  public Orders() {}',
  '  /** Sums. */',
  '  @Override',
  '  public <R> Map<String, R> total(final @Named("a") Map<String, Integer> byId, int... rest) {',
  '    /** Not a member. */',
  '    int local = 1;',
  '    return null;',
  '  }',
  '  /** Sums one. */',
  '  int total(long id) { return 0; }',
  '  /** States. */',
  '  enum State {',
  '    /** Open. */',
  '    OPEN("o"),',
  '    /** Closed. */',
  '    CLOSED { @Override String code() { return "c"; } };',
  '    /** Coded. */',
  '    State(String code) {}',
  '    /** The code. */',
  '    String code() { return ""; }',
  '  }',
  '  /** A point. */',
  '  record Point(int x, int y) {',
  '    /** Checked. */',
  '    Point {}',
  '  }',
  '  /** Marks. */',
  '  @interface Marker { /** The name. */ String value() default ""; }',
  '}',
].join('\n');

describe('javaDocComments', () => {
  it('names each documented declaration with its enclosing types and parameter types', () => {
    expect(declared(ORDERS)).toEqual([
      [3, 'Orders'],
      [6, 'Orders.TOTAL'],
      [8, 'Orders.Orders()'],
      [10, 'Orders.total(Map<String,Integer>,int...)'],
      [17, 'Orders.total(long)'],
      [19, 'Orders.State'],
      [21, 'Orders.State.OPEN'],
      [23, 'Orders.State.CLOSED'],
      [25, 'Orders.State.State(String)'],
      [27, 'Orders.State.code()'],
      [30, 'Orders.Point'],
      [32, 'Orders.Point.Point'],
      [35, 'Orders.Marker'],
      [36, 'Orders.Marker.value()'],
    ]);
    expect(
      javaDocComments(ORDERS)
        .filter(({ kind }) => kind === 'type')
        .map(({ qualifier }) => qualifier),
    ).toEqual(['Orders', 'Orders.State', 'Orders.Point', 'Orders.Marker']);
  });

  it.each([
    ['a package comment', '/** The shop. */\npackage shop;\n'],
    ['a statement in a body', 'class A {\n  void a() {\n    /** Call. */\n    run();\n  }\n}\n'],
    ['a comment that ends the file', 'class A {}\n/** Trailing. */\n'],
    [
      'a member of an anonymous class',
      'class A {\n  Runnable r = new Runnable() {\n    /** Runs. */\n    public void run() {}\n  };\n}\n',
    ],
    [
      'a doc comment inside a string',
      'class A {\n  String s = "/** Not one. */";\n  String t = """\n    /** Nor this. */\n    """;\n}\n',
    ],
    ['an empty block comment', 'class A {\n  /**/\n  int a;\n}\n'],
    [
      'a return in a body',
      'class A {\n  int a() {\n    /** The value. */\n    return 1;\n  }\n}\n',
    ],
    [
      'a banner comment starting with three or more asterisks',
      'class A {\n  /******** Lists ********/\n  public void push() {}\n  /*** Section ***/\n  public void pop() {}\n  /***/\n  public void peek() {}\n}\n',
    ],
    [
      'a single-line or boxed asterisk banner inside /** */',
      [
        'class A {',
        '  /** *** Lists *** */',
        '  public void push() {}',
        '  /** ** Section ** */',
        '  public void pop() {}',
        '  /** ***Lists*** */',
        '  public void clear() {}',
        '  /** ***** */',
        '  public void reset() {}',
        '  /**',
        '   * ********',
        '   * Lists',
        '   * ********',
        '   */',
        '  public void size() {}',
        '  /**',
        '   * ********',
        '   * ********',
        '   */',
        '  public void empty() {}',
        '  /**',
        '   * *** Lists ***',
        '   */',
        '  public void first() {}',
        '}',
      ].join('\n'),
    ],
  ])('skips %s', (_case, source) => {
    expect(declared(source)).toEqual([]);
  });

  it('keeps real /** ... */ docs even when they contain bold or asterisk text', () => {
    const source = [
      'class A {',
      '  /** Lists. */',
      '  public void lists() {}',
      '  /** **Note** */',
      '  public void note() {}',
      '  /** ** Not a short title because it has too many words here ** */',
      '  public void longTitle() {}',
      '  /** ** Sentence. ** */',
      '  public void sentence() {}',
      '  /** ** @see A ** */',
      '  public void tagged() {}',
      '  /** **   ** */',
      '  public void blankMiddle() {}',
      '  /**',
      '   * ********',
      '   * Line one.',
      '   * Line two.',
      '   * ********',
      '   */',
      '  public void multi() {}',
      '}',
    ].join('\n');

    expect(declared(source)).toEqual([
      [2, 'A.lists()'],
      [4, 'A.note()'],
      [6, 'A.longTitle()'],
      [8, 'A.sentence()'],
      [10, 'A.tagged()'],
      [12, 'A.blankMiddle()'],
      [14, 'A.multi()'],
    ]);
  });

  it('reads non-ASCII names, type-use annotations and array parameters, and survives stray @s', () => {
    const source = [
      'class Größe {',
      '  /** Wert. */',
      '  @Überprüft int wert;',
      '  /** Names. */',
      '  List<@NonNull String> names() { return null; }',
      '  /** One. */',
      '  void of(@Named(value = @X(1)) String s) {}',
      '  /** Many. */',
      '  void of(String s[]) {}',
      '  /** Odd. */',
      '  @ @ @ void odd() {}',
      '}',
    ].join('\n');

    expect(declared(source)).toEqual([
      [2, 'Größe.wert'],
      [4, 'Größe.names()'],
      [6, 'Größe.of(String)'],
      [8, 'Größe.of(String[])'],
    ]);
  });

  it('does not take a variable named record for a record', () => {
    const source = [
      'class A {',
      '  void m(Object record) {',
      '    if (record instanceof Foo f) {',
      '      /** Local. */',
      '      int local = 1;',
      '    }',
      '  }',
      '}',
    ].join('\n');

    expect(declared(source)).toEqual([]);
  });

  it('keeps prose before and after a <pre> block on its line', () => {
    const source = '/**\n * Do four. <pre>\n * four();\n * </pre> Then five.\n */\nclass A {}\n';

    expect(javaDocComments(source)[0]?.lines).toEqual([
      'Do four.',
      '```',
      'four();',
      '```',
      'Then five.',
    ]);
  });

  it('keeps the description apart from the tags, and says when a tag has text', () => {
    const source = [
      'class A {',
      '  /**',
      '   * Gets the user name.',
      '   *',
      '   * @param id the account, never null',
      '   * @return the name',
      '   */',
      '  String getUserName(String id) { return id; }',
      '  /** Gets the user name. @deprecated */',
      '  String getUser() { return ""; }',
      '  /**',
      '   * Gets the user.',
      '   * @param id',
      '   * @throws IOException',
      '   */',
      '  String getUserById(String id) { return id; }',
      '  /**',
      '   * The user.',
      '   * @author Ada',
      '   * @since 1.2',
      '   * @see Order',
      '   */',
      '  class User {}',
      '}',
    ].join('\n');

    expect(javaDocComments(source).map(({ lines, detailed }) => [lines, detailed])).toEqual([
      [['Gets the user name.'], true],
      [['Gets the user name. @deprecated'], false],
      [['Gets the user.'], false],
      [['The user.'], false],
    ]);
  });

  it('reads <pre> blocks as code and drops HTML markup and entities', () => {
    const source = [
      'class A {',
      '  /**',
      '   * Sums the <b>open</b> rows.',
      '   * <p>',
      '   * <pre>{@code',
      '   * @Override',
      '   * int sum() { return 1; }',
      '   * }</pre>',
      '   * Rounds &amp; caps.',
      '   * <pre>one()</pre>',
      '   */',
      '  int sum() { return 1; }',
      '}',
    ].join('\n');

    expect(javaDocComments(source)[0]?.lines).toEqual([
      'Sums the  open  rows.',
      '```',
      '{@code',
      '@Override',
      'int sum() { return 1; }',
      '}',
      '```',
      'Rounds   caps.',
      '```',
      'one()',
      '```',
    ]);
  });

  it('marks HTML list items in <ul>/<ol> and standalone <li> as bullets without swallowing unclosed lists', () => {
    const source = [
      'class A {',
      '  /**',
      '   * Returns the effective limit.',
      '   * <ul>',
      '   *   <li>null input: default limit</li>',
      '   *   <li>negative:',
      '   *       rejected</li>',
      '   *   <li>- already bulleted</li>',
      '   * </ul>',
      '   * <ol><li>first</li><li>second</li></ol> After list.',
      '   */',
      '  int limit(Integer requested) { return 0; }',
      '  /**',
      '   * Unclosed list:',
      '   * <ul>',
      '   *   <li>one case',
      '   * Plain line after.',
      '   * @param x the input',
      '   */',
      '  int other(int x) { return x; }',
      '}',
    ].join('\n');

    expect(javaDocComments(source).map(({ lines, detailed }) => [lines, detailed])).toEqual([
      [
        [
          'Returns the effective limit.',
          '- null input: default limit',
          '- negative:',
          '- rejected',
          '- already bulleted',
          '- first',
          '- second',
          'After list.',
        ],
        false,
      ],
      [['Unclosed list:', '- one case', 'Plain line after.'], true],
    ]);
  });

  it('ignores list tags inside {@code} and {@literal} and opens a list only when it is closed later', () => {
    const prose = Array.from({ length: 12 }, (_, i) => `   * Prose ${String(i + 1)}.`);
    const source = [
      'class A {',
      '  /**',
      '   * Closes with {@code </ul>} then {@code <ul>}',
      ...prose,
      '   */',
      '  int quoted() { return 0; }',
      '  /**',
      '   * Closes with </ul> then opens <ul>',
      ...prose,
      '   */',
      '  int stray() { return 0; }',
      '}',
    ].join('\n');

    const comments = javaDocComments(source).map(({ lines }) => lines);

    expect(comments.map((lines) => lines.length)).toEqual([13, 14]);
    expect(comments.flat().filter((line) => line.startsWith('- '))).toEqual([]);
  });

  it('reads a Markdown doc comment of /// lines, but not a //// banner', () => {
    const source = [
      'class A {',
      '  /// Sums the rows.',
      '  ///',
      '  /// ```',
      '  /// sum();',
      '  /// ```',
      '  int sum() { return 1; }',
      '  //// Section',
      '  int count() { return 1; }',
      '}',
    ].join('\n');

    expect(javaDocComments(source)).toEqual([
      {
        line: 2,
        name: 'sum',
        qualifier: 'A.sum()',
        lines: ['Sums the rows.', '```', 'sum();', '```'],
        detailed: false,
      },
    ]);
  });

  it.each([
    ['a type keyword without a name', '/** Doc. */\nclass'],
    ['a type keyword followed by a reserved word', '/** Doc. */\nclass extends Base {}'],
    ['an annotation mark without a type', '/** Doc. */\n@ 1'],
  ])('finds no declaration for %s', (_name, source) => {
    expect(declared(source)).toEqual([]);
  });

  it('keeps a </pre> that closes nothing in the text', () => {
    const source = '/**\n * Sums.</pre> more\n */\nclass A {}';

    expect(javaDocComments(source)[0]?.lines).toEqual(['Sums.</pre> more']);
  });
});

describe('members that look like declarations', () => {
  const inType = (kind: string, member: string) =>
    [kind + ' A {', '  /** D. */', '  ' + member, '}'].join('\n');

  it.each([
    [
      'a parameter without a name',
      inType('class', 'void m(List<String>);'),
      [[2, 'A.m(List<String>)']],
    ],
    ['a statement', inType('class', 'return;'), []],
    ['an enum constant with a value', inType('enum', 'ONE = 1;'), []],
    ['a field with a block', inType('class', 'int x { }'), []],
    ['a type without a body', ['/** D. */', 'class A;'].join('\n'), [[1, 'A']]],
  ])('reads %s', (_name, source, expected) => {
    expect(declared(source)).toEqual(expected);
  });
});

describe('javaDocComments of a record with annotated components', () => {
  it('names the record and its members, past the parentheses of the annotations', () => {
    const source = [
      '/** A point. */',
      'record Point(@Min(value = (0)) int x) {',
      '  /** Sums. */',
      '  int sum() { return x; }',
      '}',
    ].join('\n');

    expect(declared(source)).toEqual([
      [1, 'Point'],
      [3, 'Point.sum()'],
    ]);
  });
});
