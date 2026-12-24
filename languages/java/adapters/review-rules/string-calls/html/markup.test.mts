import { UNESCAPED_HTML_RULE } from '../../../../catalog/rules/review-rule-names.mts';
import { describe, expect, it } from 'vitest';
import {
  type LocatedFinding,
  type ReadFindings,
  ruleLineRunners,
} from '../../test-support/scratch-scanner.mts';
import { readStringCallFindings as untypedRead } from '../string-calls.mts';

const read: ReadFindings<LocatedFinding> = untypedRead;

const { java, kotlin } = ruleLineRunners({
  prefix: 'nitpicker-jvm-markup-',
  read,
  rule: UNESCAPED_HTML_RULE,
  className: 'Pages',
  javaImports: '',
});

describe('a format call that has no format string to read', () => {
  it('reads an interpolated Kotlin pattern as a template only', () => {
    expect(
      kotlin('fun row(name: String, value: String) = String.format("<td>$name %s", value)'),
    ).toEqual([3]);
  });

  it('skips a format call without arguments', () => {
    expect(java('String row(java.text.Format layout) {\n  return layout.format();\n}')).toEqual([]);
  });
});

describe('Java HTML strings', () => {
  it('reports a value concatenated or formatted into markup without escaping', () => {
    expect(
      java(
        'String link(String url, String title) {\n  return "<a href=\\"" + url + "\\">" + title + "</a>";\n}',
      ),
    ).toEqual([4]);
    expect(
      java('String row(String name) {\n  return String.format("<td>%s</td>", name);\n}'),
    ).toEqual([4]);
    expect(java('String row(String name) {\n  return "<td>%s</td>".formatted(name);\n}')).toEqual([
      4,
    ]);
    expect(
      java(
        'void write(StringBuilder out, String alt) {\n  out.append("<img alt=\\"" + alt + "\\">");\n}',
      ),
    ).toEqual([4]);
  });

  it('reads a text block passed to format or formatted as a format string', () => {
    const block = '"""\n  <td>%s</td>"""';
    expect(java(`String row(String x) {\n  return String.format(${block}, x);\n}`)).toEqual([4]);
    expect(java(`String row(String x) {\n  return ${block}.formatted(x);\n}`)).toEqual([5]);
    expect(
      java(`String row(int x) {\n  return String.format(${block}, escapeHtml(x));\n}`),
    ).toEqual([]);
  });

  it('leaves escaped, numeric, constant and non-markup strings alone', () => {
    expect(
      java('String row(String name) {\n  return "<td>" + HtmlUtils.htmlEscape(name) + "</td>";\n}'),
    ).toEqual([]);
    expect(
      java(
        'String row(String name) {\n  return String.format("<td>%s</td>", escapeHtml(name));\n}',
      ),
    ).toEqual([]);
    expect(
      java(
        'String row(java.util.List<String> names) {\n  return "<td>" + names.size() + "</td>";\n}',
      ),
    ).toEqual([]);
    expect(
      java('String row(int count) {\n  return String.format("<td>%d</td>", count);\n}'),
    ).toEqual([]);
    expect(java('String row() {\n  return "<td>" + "static" + "</td>";\n}')).toEqual([]);
    expect(java('String row(int n) {\n  return "<td>" + n + "</td>";\n}')).toEqual([]);
    expect(java('String row(long n) {\n  return String.format("<td>%s</td>", n);\n}')).toEqual([]);
    expect(
      java(
        'void check(String to) {\n  throw new IllegalStateException("<Link to=\\"" + to + "\\"> is bad: <div>");\n}',
      ),
    ).toEqual([]);
    expect(
      java('void check(String to) {\n  log.warn("<div> in " + to + " is not allowed");\n}'),
    ).toEqual([]);
    expect(java('String row(String to) {\n  return "<Link to=" + to + ">";\n}')).toEqual([]);
    expect(java('String compare(String left) {\n  return "if a<b then " + left;\n}')).toEqual([]);
    expect(java('String row(String name) {\n  return "name: " + name;\n}')).toEqual([]);
  });

  it('reads a word in angle brackets after a flag in usage text as a placeholder', () => {
    const usage = (text: string) => java(`String usage(String name) {\n  return ${text};\n}`);

    expect(usage('"usage: " + name + " --label <label>"')).toEqual([]);
    expect(usage('String.format("%s --title=<title> --form <form>", name)')).toEqual([]);
    expect(usage('"--label <label> <b>" + name + "</b>"')).toEqual([4]);
    expect(kotlin('fun usage(name: String) = "$name --label <label>"')).toEqual([]);
    expect(kotlin('fun usage(name: String) = "<label>$name</label>"')).toEqual([3]);
  });
});

describe('Java HTML strings with values that cannot hold user data', () => {
  it('leaves constants, class names, literal-only locals and enum values alone', () => {
    expect(
      java(
        [
          'enum Kind { OK, FAIL }',
          'static final String NOTE = "<p>x</p>";',
          'static final String DOC = "<p>y</p>" + NOTE + Limits.MAX_NOTE;',
          'String page(Kind k, boolean cond) {',
          '  String title = "A";',
          '  if (cond) title = "B";',
          '  return "<html><title>" + title + "</title>" + k + Key.class.getName() + "</html>";',
          '}',
        ].join('\n'),
      ),
    ).toEqual([]);
  });

  it('still reports request values and locals that take another value', () => {
    expect(
      java('String q(Request request) {\n  return "<b>" + request.getParameter("q") + "</b>";\n}'),
    ).toEqual([4]);
    expect(
      java(
        [
          'String page(String name, boolean cond) {',
          '  String title = "A";',
          '  if (cond) title = name;',
          '  return "<title>" + title + "</title>";',
          '}',
          'String other(String title) {',
          '  return "<b>" + title + "</b>";',
          '}',
        ].join('\n'),
      ),
    ).toEqual([6, 9]);
  });

  it('reports names that are only safe somewhere else in the file', () => {
    expect(
      java(
        [
          'enum Color { RED }',
          'String a(Color c) { return "<b>" + c + "</b>"; }',
          'String b(String c) { return "<b>" + c + "</b>"; }',
          'String link(String URL) { return "<a href=" + URL + ">"; }',
          'String name = "x";',
          'void rename(Text other, String value) { other.name = value; }',
          'String show() { return "<b>" + name + "</b>"; }',
        ].join('\n'),
      ),
    ).toEqual([4, 5, 6, 9]);
  });
});

describe('Kotlin HTML strings', () => {
  it('reports a template that puts a value into markup', () => {
    expect(kotlin('fun row(name: String): String =\n  "<td>$name</td>"')).toEqual([4]);
    expect(kotlin(`fun link(user: User): String =\n  "<a href=\\"\${user.url}\\">x</a>"`)).toEqual([
      4,
    ]);
  });

  it('leaves escaped and numeric template parts alone', () => {
    expect(kotlin(`fun row(name: String): String =\n  "<td>\${escapeHtml(name)}</td>"`)).toEqual(
      [],
    );
    expect(kotlin(`fun row(items: List<String>): String =\n  "<td>\${items.size}</td>"`)).toEqual(
      [],
    );
    expect(kotlin('fun row(): String =\n  "<td>static</td>"')).toEqual([]);
    expect(kotlin('fun row(n: Int): String =\n  "<td>$n</td>"')).toEqual([]);
    expect(kotlin('fun row(): String =\n  "<td>$TITLE ${Limits.MAX_NOTE}</td>"')).toEqual([]);
    expect(kotlin('fun row(TITLE: String): String =\n  "<td>$TITLE</td>"')).toEqual([4]);
    expect(
      kotlin('fun row(to: String): Nothing =\n  throw IllegalStateException("<div id=$to>")'),
    ).toEqual([]);
  });
});

describe('markup built in unusual places', () => {
  it('reports markup concatenated in parentheses and at the top of a Kotlin file', () => {
    expect(java('String a(String x) {\n  String s = ("<b>" + x);\n  return s;\n}')).toEqual([4]);
    expect(kotlin('}\nval page = "<b>" + title\nclass Rest {')).toEqual([4]);
  });

  it('reads as many format values as there are verbs and no more', () => {
    expect(java('String a() {\n  return "<p></p>".formatted();\n}')).toEqual([]);
    expect(java('String a() {\n  return String.format("<p>%s %s</p>", 1);\n}')).toEqual([]);
  });
});
