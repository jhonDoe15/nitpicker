import { describe, expect, it } from 'vitest';
import {
  braceDepths as untypedBraceDepths,
  closingIndex as untypedClosingIndex,
  enclosingOpen as untypedEnclosingOpen,
  isCompositionRoot as untypedIsCompositionRoot,
  lineText as untypedLineText,
  literalAt as untypedLiteralAt,
  splitArguments as untypedSplitArguments,
} from './kotlin-source.mts';
import { type Literal, type Scanned, lineOf, scanKotlinSource } from './typed/typed-scan.mts';

type Argument = {
  start: number;
  end: number;
};

const braceDepths: (code: string) => Int32Array = untypedBraceDepths;
const closingIndex: (code: string, open: number) => number = untypedClosingIndex;
const enclosingOpen: (code: string, offset: number) => number = untypedEnclosingOpen;
const isCompositionRoot: (scanned: Scanned) => boolean = untypedIsCompositionRoot;
const lineText: (scanned: Scanned, line: number) => string = untypedLineText;
const literalAt: (scanned: Scanned, offset: number) => Literal | undefined = untypedLiteralAt;
const splitArguments: (code: string, open: number) => { close: number; parts: Argument[] } =
  untypedSplitArguments;

describe('scanKotlinSource', () => {
  it('blanks comments and string bodies in place and keeps every line where it was', () => {
    const source = 'val a = "x // y" // note\n/* one\n two */ val b = 1\n';
    const { code, comments, literals } = scanKotlinSource(source);

    expect(code).toHaveLength(source.length);
    expect(code.split('\n')).toEqual([
      'val a = "      "        ',
      '      ',
      '        val b = 1',
      '',
    ]);
    expect(comments.map(({ kind, text }) => [kind, text])).toEqual([
      ['line', ' note'],
      ['block', ' one\n two '],
    ]);
    expect(literals.map(({ text, template }) => [text, template])).toEqual([['x // y', false]]);
  });

  it('keeps the code of a template expression in contextCode and blanks its text and comments', () => {
    const source = `val a = "id: \${row["order_id"] /* c */}"\nval b = "cost $\`x\` dollars"\n`;
    const { contextCode, literals } = scanKotlinSource(source);

    expect(contextCode.split('\n')).toEqual([
      'val a = "      row["        "]         "',
      'val b = "                 "',
      '',
    ]);
    expect(literals.map(({ text, template }) => [text, template])).toEqual([
      [`id: \${row["order_id"] /* c */}`, true],
      ['order_id', false],
      ['cost $`x` dollars', true],
    ]);
  });

  it('reads templates, raw strings, nested comments, KDoc and character literals', () => {
    const source = `val a = "hi $name \${f("}")}"\nval r = """a"b"""\n/* x /* y */ z */\n/** doc */\nval c = '"'\nval d = "\\$x"\n`;
    const scanned = scanKotlinSource(source);

    expect(scanned.literals.map(({ text, template, raw }) => [text, template, raw])).toEqual([
      [`hi $name \${f("}")}`, true, false],
      ['}', false, false],
      ['a"b', false, true],
      ['\\$x', false, false],
    ]);
    expect(scanned.comments.map(({ kind }) => kind)).toEqual(['block', 'doc']);
    expect(scanned.code).not.toMatch(/[xyz"]\s*\*\//);
    expect(lineText(scanned, 5)).toBe("val c = '\"'");
  });

  it('reads escaped quotes, a backslash before a raw string end and empty strings', () => {
    const source = 'val a = "\\"" + ""\nval b = """C:\\"""\nval c = """"""\n';

    expect(scanKotlinSource(source).literals.map(({ text, raw }) => [text, raw])).toEqual([
      ['\\"', false],
      ['', false],
      ['C:\\', true],
      ['', true],
    ]);
  });

  it('closes a string left open at the end of a line', () => {
    const scanned = scanKotlinSource('val a = "open\nval b = 1\n');

    expect(scanned.code.split('\n')[1]).toBe('val b = 1');
  });
});

describe('position helpers', () => {
  const source = 'fun f(a: Int, b: (Int) -> Unit = {}, c: String = "x,y") {\n    g(1)\n}\n';
  const scanned = scanKotlinSource(source);

  it('maps offsets to lines and finds the literal that starts at a quote', () => {
    expect(lineOf(scanned, source.indexOf('g('))).toBe(2);
    expect(literalAt(scanned, source.indexOf('"x,y"'))?.text).toBe('x,y');
    expect(literalAt(scanned, source.indexOf('x,y'))).toBeUndefined();
  });

  it('splits arguments at top-level commas only and finds matching braces', () => {
    const open = scanned.code.indexOf('(');
    const { close, parts } = splitArguments(scanned.code, open);

    expect(scanned.code[close]).toBe(')');
    expect(parts.map(({ start, end }) => source.slice(start, end).trim())).toEqual([
      'a: Int',
      'b: (Int) -> Unit = {}',
      'c: String = "x,y"',
    ]);
    const body = scanned.code.indexOf('{\n');
    expect(closingIndex(scanned.code, body)).toBe(source.lastIndexOf('}'));
    expect(enclosingOpen(scanned.code, source.indexOf('g('))).toBe(body);
    expect(braceDepths(scanned.code)[source.indexOf('g(')]).toBe(1);
  });
});

describe('isCompositionRoot', () => {
  it.each([
    ['a main function', 'fun main() {\n}\n'],
    ['a main with arguments', 'fun main(args: Array<String>) = run(args)\n'],
    [
      'a static main in an object',
      'object Cli {\n    @JvmStatic\n    fun main(args: Array<String>) {}\n}\n',
    ],
    [
      'a static main in a companion',
      'class Cli {\n    companion object {\n        @JvmStatic fun main(args: Array<String>) {}\n    }\n}\n',
    ],
    ['a Spring Boot application', '@SpringBootApplication\nclass ShopApplication\n'],
    ['a Ktor module', 'fun Application.module() {\n}\n'],
  ])('knows %s', (_name, source) => {
    expect(isCompositionRoot(scanKotlinSource(source))).toBe(true);
  });

  it.each([
    [
      'a main without JvmStatic in an object',
      'object Cli {\n    fun main(args: Array<String>) {}\n}\n',
    ],
    ['a member named main', 'class Shop {\n    fun main() {}\n}\n'],
    ['a main in a comment', '// fun main() {}\nfun other() {}\n'],
  ])('does not take %s for one', (_name, source) => {
    expect(isCompositionRoot(scanKotlinSource(source))).toBe(false);
  });
});

describe('source that ends or breaks off inside a literal', () => {
  it('leaves a quote that opens no character literal in the code', () => {
    expect(scanKotlinSource("val a = 'ab'\n").code).toBe("val a = 'ab'\n");
  });

  it('closes a template nobody ends', () => {
    expect(scanKotlinSource('val a = "${x').literals.map(({ text }) => text)).toEqual(['${x']);
  });

  it('reads the last line, which has no line break', () => {
    expect(lineText(scanKotlinSource('val a = 1\nval b = 2'), 2)).toBe('val b = 2');
  });

  it('finds no end for a position that holds no bracket', () => {
    expect(closingIndex('f(x)', 0)).toBe(4);
  });
});

describe('backticked names', () => {
  it('read quotes, braces and comment marks in a name as part of the name', () => {
    const source = 'fun `say "hi {//`() { val a = "b" }\n';
    const { code, comments, literals } = scanKotlinSource(source);

    expect(code).toBe('fun `say  hi    `() { val a = " " }\n');
    expect(comments).toEqual([]);
    expect(literals.map(({ text }) => text)).toEqual(['b']);
  });

  it('leaves a backtick in a string to the string', () => {
    const { literals } = scanKotlinSource('val a = "`" + "x`"\n');

    expect(literals.map(({ text }) => text)).toEqual(['`', 'x`']);
  });
});
