import { describe, expect, it } from 'vitest';
import { parseSource as parse } from '../max-value-sums/source/source-file.mts';
import { findCaseLookups } from './case-lookups.mts';

function java(members: string) {
  const text = `import java.util.*;\nclass Audit {\n${members}\n}\n`;
  return findCaseLookups(parse(text, { file: 'Audit.java', kotlin: false })).map(
    ({ kind }) => kind,
  );
}

function kotlin(members: string) {
  return findCaseLookups(
    parse(`class Audit {\n${members}\n}\n`, { file: 'Audit.kt', kotlin: true }),
  ).map(({ kind }) => kind);
}

describe('CaseMismatchedLookup in Java', () => {
  it('reports a lower-cased key looked up in a literal collection with capitals', () => {
    expect(
      java(
        'boolean has(String n) { Set<String> names = Set.of("GET", "POST"); return names.contains(n.toLowerCase()); }',
      ),
    ).toEqual(['original']);
    expect(
      java(
        'static final List<String> NAMES = List.of("Get", ' +
          '"post");\nboolean has(String n) { return ' +
          'NAMES.contains(n.toLowerCase()); }',
      ),
    ).toEqual(['original']);
    expect(
      java(
        'boolean has(String n) { List<String> names = ' +
          'Arrays.asList("a", "B"); return ' +
          'names.indexOf(n.toLowerCase(Locale.ROOT)) >= 0; }',
      ),
    ).toEqual(['original']);
  });

  it('reports a lookup in a copy of a parameter and a key filled normalized but read raw', () => {
    expect(
      java(
        'boolean has(Collection<String> values, String n) { ' +
          'Set<String> copy = new HashSet<>(values); return ' +
          'copy.contains(n.toLowerCase()); }',
      ),
    ).toEqual(['original']);
    expect(
      java(
        'void put(String name) { index.put(name.toLowerCase(), 1); ' +
          '}\nInteger find(String name) { return index.get(name); }',
      ),
    ).toEqual([]);
    expect(
      java(
        'Integer find(String name) { index.put(name.toLowerCase(), 1); return index.get(name); }',
      ),
    ).toEqual(['raw']);
    expect(
      java(
        'void put(String name) { this.index.put(name.toLowerCase(), ' +
          '1); }\nInteger find(String name) { return ' +
          'this.index.get(name); }',
      ),
    ).toEqual(['raw']);
  });

  it('leaves normalized collections and keys alone', () => {
    expect(
      java(
        'boolean has(String n) { Set<String> names = Set.of("get", "post"); return names.contains(n.toLowerCase()); }',
      ),
    ).toEqual([]);
    expect(
      java(
        'boolean has(String n) { Set<String> names = Set.of("GET"); return names.contains(n.toUpperCase()); }',
      ),
    ).toEqual([]);
    expect(
      java(
        'boolean has(Collection<String> values, String n) { return values.contains(n.toLowerCase()); }',
      ),
    ).toEqual([]);
    expect(
      java(
        'boolean has(Collection<String> values, String n) { ' +
          'Set<String> copy = new HashSet<>(values); return ' +
          'copy.contains(n); }',
      ),
    ).toEqual([]);
    expect(
      java(
        'Integer find(String name) { String key = name.toLowerCase(); index.put(key, 1); return index.get(key); }',
      ),
    ).toEqual([]);
    expect(
      java(
        'Integer find(String a, String b) { index.put(a.toLowerCase(), 1); return index.get(b); }',
      ),
    ).toEqual([]);
  });
});

describe('CaseMismatchedLookup receivers and initializers', () => {
  const lookup = (field: string, receiver: string) =>
    java(`${field}\nboolean has(String n) { return ${receiver}.contains(n.toLowerCase()); }`);

  it('traces a field read through this and a qualified collection factory', () => {
    const field = 'static final Set<String> NAMES = Set.of("Ab");';
    expect(lookup(field, 'this.NAMES')).toEqual(['original']);
    expect(lookup('Set<String> names = java.util.Set.of("Ab");', 'names')).toEqual(['original']);
  });

  it('does not take a local of the same name for the field read through this', () => {
    expect(
      java(
        'void fill() { Set<String> names = Set.of("Ab"); }\nSet<String> names;\n' +
          'boolean has(String n) { return this.names.contains(n.toLowerCase()); }',
      ),
    ).toEqual([]);
  });

  it('does not read a later copy of a parameter as the initializer', () => {
    expect(
      java(
        'boolean has(List<String> input, String key) { Set<String> names = OTHER; ' +
          'Object c = new HashSet<>(input); return names.contains(key.toLowerCase()); }',
      ),
    ).toEqual([]);
  });
});

describe('CaseMismatchedLookup in Kotlin', () => {
  it('reports the same forms', () => {
    expect(
      kotlin(
        'fun has(n: String): Boolean { val names = setOf("GET", "POST"); return names.contains(n.lowercase()) }',
      ),
    ).toEqual([]);
    expect(
      kotlin(
        'fun find(name: String): Int? { index.put(name.lowercase(), 1); return index.get(name) }',
      ),
    ).toEqual(['raw']);
  });
});
