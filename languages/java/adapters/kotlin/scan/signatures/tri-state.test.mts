import { describe, expect, it } from 'vitest';
import { type Check, type Subjected, lineOf, scanKotlinSource } from '../typed/typed-scan.mts';
import { triStateBooleans as untypedTriStateBooleans } from './tri-state.mts';

const triStateBooleans: Check<Subjected> = untypedTriStateBooleans;

function found(source: string) {
  const scanned = scanKotlinSource(source);
  return triStateBooleans(scanned).map((reported) => [
    reported.rule,
    lineOf(scanned, reported.offset),
    reported.subject,
  ]);
}

describe('triStateBooleans', () => {
  it.each([
    ['a parameter', 'fun run(force: Boolean?) {}\n', [['TriStateBoolean', 1, 'run(force)']]],
    [
      'a parameter with a default',
      'fun run(name: String, force: Boolean? = null) {}\n',
      [['TriStateBoolean', 1, 'run(force)']],
    ],
    ['a return type', 'fun find(): Boolean? = null\n', [['TriStateBoolean', 1, 'find()']]],
    [
      'a property on a last line without a newline',
      'class P { var on: Boolean? = null }',
      [['TriStateBoolean', 1, 'on']],
    ],
    [
      'a constructor property',
      'data class Options(val verbose: Boolean?, val quiet: Boolean)\n',
      [['TriStateBoolean', 1, 'Options(verbose)']],
    ],
    [
      'a class property',
      'class Check {\n    var enabled: Boolean? = null\n}\n',
      [['TriStateBoolean', 2, 'enabled']],
    ],
    ['a top-level property', 'val seen: Boolean? = null\n', [['TriStateBoolean', 1, 'seen']]],
    [
      'a secondary constructor',
      'class Check {\n    constructor(force: Boolean?)\n}\n',
      [['TriStateBoolean', 2, 'constructor(force)']],
    ],
  ])('flags %s', (_name, source, expected) => {
    expect(found(source)).toEqual(expected);
  });

  it('flags a property of a class that is not mapped', () => {
    expect(
      found(
        '@Entity\nclass Row {\n    var seen: Boolean? = null\n}\nclass Plain {\n    var seen: Boolean? = null\n}\n',
      ),
    ).toEqual([['TriStateBoolean', 6, 'seen']]);
  });

  it.each([
    ['a non-null Boolean', 'fun run(force: Boolean): Boolean = force\n'],
    ['an override parameter', 'class A : B {\n    override fun run(force: Boolean?) {}\n}\n'],
    ['an override property', 'class A : B {\n    override val seen: Boolean? = null\n}\n'],
    ['a local variable', 'fun run() {\n    val found: Boolean? = lookup()\n    use(found)\n}\n'],
    ['a type argument', 'fun run(flags: List<Boolean?>) {}\n'],
    ['a function type', 'fun run(check: (Boolean?) -> Unit) {}\n'],
    ['another nullable type', 'fun run(name: String?, count: Int?) {}\n'],
    ['a name that ends in Boolean', 'fun run(force: MyBoolean?) {}\n'],
    [
      'an override on the line above',
      'class A : B {\n    override\n    fun run(force: Boolean?) {}\n}\n',
    ],
    [
      'a column property',
      'class Row {\n    @Column(name = "seen")\n    var seen: Boolean? = null\n}\n',
    ],
    ['a serial name parameter', 'class Row(@SerialName("seen") val seen: Boolean?)\n'],
    ['a json property parameter', 'fun run(@JsonProperty("force") force: Boolean?) {}\n'],
    ['the properties of an entity', '@Entity\nclass Row {\n    var seen: Boolean? = null\n}\n'],
    [
      'the constructor properties of a serializable class',
      '@Serializable\ndata class Row(val seen: Boolean?, val name: String)\n',
    ],
  ])('passes %s', (_name, source) => {
    expect(found(source)).toEqual([]);
  });
});

describe('triStateBooleans on bound configuration properties', () => {
  const imports = 'import jakarta.validation.constraints.NotNull\n';
  const header = '@Validated\n@ConfigurationProperties("feature")\n';

  it.each([
    ['a validated property', `${header}class P {\n    @NotNull\n    var on: Boolean? = null\n}\n`],
    ['a property with a default', `${header}class P {\n    var on: Boolean? = true\n}\n`],
    ['a constructor default', `${header}class P(val on: Boolean? = false)\n`],
  ])('skips %s', (_name, source) => {
    expect(found(`${imports}${source}`)).toEqual([]);
  });

  const required = 'class P {\n    @NotNull\n    var on: Boolean? = null\n}\n';

  it.each([
    ['without validation', `@ConfigurationProperties("a")\n${required}`],
    ['outside bound properties', `@Validated\n${required}`],
    ['with no constraint or default', `${header}class P(val on: Boolean?)\n`],
    ['with a boolean argument', `${header}class P(val on: Boolean? = find(strict = false))\n`],
    [
      'with a boolean annotation',
      `${header}class P {\n    @Foo(on = true) var on: Boolean? = null\n}\n`,
    ],
  ])('keeps a property %s', (_name, source) => {
    expect(found(`${imports}${source}`)).toHaveLength(1);
  });
});
