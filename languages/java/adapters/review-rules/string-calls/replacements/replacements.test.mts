import { EXPANDING_REPLACEMENT_RULE } from '../../../../catalog/rules/review-rule-names.mts';
import { describe, expect, it } from 'vitest';
import {
  type LocatedFinding,
  type ReadFindings,
  ruleLineRunners,
} from '../../test-support/scratch-scanner.mts';
import { parseSource } from '../../max-value-sums/source/source-file.mts';
import { readStringCallFindings as untypedRead } from '../string-calls.mts';
import { findExpandingReplacements } from './replacements.mts';

const read: ReadFindings<LocatedFinding> = untypedRead;

const { java, kotlin } = ruleLineRunners({
  prefix: 'nitpicker-jvm-replacement-',
  read,
  rule: EXPANDING_REPLACEMENT_RULE,
  className: 'Fill',
  javaImports: 'import java.util.regex.Matcher;\n',
});

describe('Java expanding replacements', () => {
  it('reports a runtime replacement given to replaceAll or replaceFirst', () => {
    expect(
      java(
        'String fill(String text, String name) {\n  return text.replaceAll("\\\\{name}", name);\n}',
      ),
    ).toEqual([5]);
    expect(
      java(
        'String fill(String path, String ns) {\n  return path.replaceFirst("^/api", "/" + ns + "/api");\n}',
      ),
    ).toEqual([5]);
    expect(
      java(
        'String fill(Matcher matcher, String name) {\n  return matcher.replaceAll(name.trim());\n}',
      ),
    ).toEqual([5]);
  });

  it('leaves constants, quoted values and literal replace alone', () => {
    expect(java('String fill(String text) {\n  return text.replaceAll("(a)", "$1b");\n}')).toEqual(
      [],
    );
    expect(
      java(
        'static final String NAME = "x";\nString fill(String text) {\n  return text.replaceAll("a", NAME);\n}',
      ),
    ).toEqual([]);
    expect(
      java(
        'String fill(String text, String name) {\n  return text.replaceAll("a", Matcher.quoteReplacement(name));\n}',
      ),
    ).toEqual([]);
    expect(
      java('String fill(String text, String name) {\n  return text.replace("{name}", name);\n}'),
    ).toEqual([]);
    expect(
      java(
        'String fill(String text, boolean on, int n) {\n  return text.replaceAll("a", String.format("x: %s %d\\n", on, n));\n}',
      ),
    ).toEqual([]);
    expect(
      java(
        'String fill(String text, boolean on) {\n  return text.replaceAll("a", "x: %s".formatted(on));\n}',
      ),
    ).toEqual([]);
    expect(
      java('String fill(String text, Kind kind) {\n  return text.replaceAll("a", kind.name());\n}'),
    ).toEqual([]);
    expect(
      java(
        'enum Kind { A }\nString fill(String text, Kind kind) {\n  return text.replaceAll("a", kind.value());\n}',
      ),
    ).toEqual([]);
    expect(
      java(
        'String fill(Matcher matcher) {\n  return matcher.replaceAll(result -> result.group(1));\n}',
      ),
    ).toEqual([]);
    expect(
      java(
        'void fill(java.util.List<String> items, java.util.function.UnaryOperator<String> op) {\n  items.replaceAll(op);\n}',
      ),
    ).toEqual([]);
  });
});

describe('Kotlin expanding replacements', () => {
  it('reports a runtime replacement given to a Regex', () => {
    expect(
      kotlin('fun fill(text: String, name: String): String =\n  text.replace(Regex("a"), name)'),
    ).toEqual([4]);
    expect(
      kotlin(
        'val PLACEHOLDER = Regex("a")\nfun fill(text: String, name: String): String =\n  PLACEHOLDER.replace(text, "<$name>")',
      ),
    ).toEqual([5]);
    expect(
      kotlin(
        'fun fill(text: String, name: String): String =\n  text.replaceFirst("a".toRegex(), name)',
      ),
    ).toEqual([4]);
  });

  it('leaves constants, escaped values, lambdas and string replace alone', () => {
    expect(kotlin('fun fill(text: String): String =\n  text.replace(Regex("(a)"), "$1b")')).toEqual(
      [],
    );
    expect(
      kotlin(
        'fun fill(text: String, name: String): String =\n  text.replace(Regex("a"), Regex.escapeReplacement(name))',
      ),
    ).toEqual([]);
    expect(
      kotlin('fun fill(text: String, name: String): String =\n  text.replace(Regex("a")) { name }'),
    ).toEqual([]);
    expect(
      kotlin('fun fill(text: String, name: String): String =\n  text.replace("{name}", name)'),
    ).toEqual([]);
  });
});

describe('which calls expand their replacement', () => {
  it('reports the replaceAll of a matcher created in place', () => {
    expect(
      java('String f(Pattern p, String s, String r) {\n  return p.matcher(s).replaceAll(r);\n}'),
    ).toEqual([5]);
  });

  it('leaves a one-argument replaceAll on something that is no matcher', () => {
    expect(
      java('String f(List<String> s, String r) {\n  return names().replaceAll(r);\n}'),
    ).toEqual([]);
  });

  it('leaves a one-argument replaceAll on an array element', () => {
    expect(java('String f(List<String>[] s, String r) {\n  return s[0].replaceAll(r);\n}')).toEqual(
      [],
    );
  });

  it('leaves the literal replaceAll of a Kotlin list', () => {
    expect(
      kotlin('fun f(items: MutableList<String>, r: String) {\n  items.replaceAll { r }\n}'),
    ).toEqual([]);
    expect(kotlin('fun f(s: String, r: String) {\n  s.replaceAll("a", r)\n}')).toEqual([]);
  });
});

describe('a source cut off inside a call', () => {
  it('has no replacement to judge', () => {
    const cut = parseSource('text.replaceAll(', { file: 'Fill.java', kotlin: false });

    expect(findExpandingReplacements(cut)).toEqual([]);
  });
});
