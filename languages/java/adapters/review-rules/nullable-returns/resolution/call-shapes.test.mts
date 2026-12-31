import { describe, expect, it } from 'vitest';
import { MARK, flaggedReport, peers, reported, sample } from '../test-support/samples.mts';

const FIND = `  String find(String key) {
    String found = null;
    if (key.length() > 1) {
      found = key;
    }
    return found;
  }`;

function outcome(body: string): { found: string[]; marked: string[] } {
  return flaggedReport(sample(`${FIND}\n${body}`));
}

describe('NullableReturnUse: where the result goes', () => {
  it.each([
    ['copied by a static factory', `String x = find("a"); return List.copyOf(x); ${MARK}`],
    ['switched on', `String x = find("a"); switch (x) { default: return null; } ${MARK}`],
    ['dereferenced after a condition', `if (ready) find("a").trim(); return null; ${MARK}`],
    ['dereferenced after a comparison', `if (a == b) find("a").trim(); return null; ${MARK}`],
  ])('reports a result %s', (_, statement) => {
    const { found, marked } = outcome(`  Object use(boolean ready, int a, int b) {
    ${statement}
  }`);
    expect(found).toEqual(marked);
  });

  it.each([
    ['handed to requireNonNull', 'String x = Objects.requireNonNull(find("a")); x.trim();'],
    ['only returned', 'return find("a");'],
    ['tested by an ordinary call', 'String x = find("a"); takes(x);'],
  ])('stays quiet for a result %s', (_, statement) => {
    const { found } = outcome(`  Object use() {
    ${statement}
  }
  void takes(String value) {}
  void takes(Integer value) {}`);
    expect(found).toEqual([]);
  });

  it.each([
    ['in a block', 'if (key == null) {\n      return null;\n    }'],
    ['without a block', 'if (key == null) return null;'],
  ])('does not take a null return for a null parameter %s as nullable', (_, guard) => {
    const echo = (statement: string): string[] =>
      reported({
        'Sample.java': sample(`  String echo(String key) {
    ${statement}
    return key.trim();
  }
  void use() {
    echo("a").trim();
  }
${peers('echo', 1)}`),
      });
    expect(echo(guard)).toEqual([]);
    expect(echo(guard.replace('key == null', 'ready'))).toHaveLength(1);
  });

  it('does not take a local that is never returned as nullable', () => {
    const keep = (result: string): string[] =>
      reported({
        'Sample.java': sample(`  String keep(boolean on) {
    String found = null;
    if (on) {
      found = "x";
    }
    return ${result};
  }
  void use() {
    keep(true).trim();
  }
${peers('keep', 1)}`),
      });
    expect(keep('"y"')).toEqual([]);
    expect(keep('found')).toHaveLength(1);
  });

  it('reads a class cut off before its body without failing', () => {
    expect(reported({ 'Sample.java': 'class Broken;' })).toEqual([]);
  });

  it('reports a result locked on', () => {
    const { found, marked } = outcome(`  void use() {
    String x = find("a");
    synchronized (x) { } ${MARK}
  }`);
    expect(found).toEqual(marked);
  });
});

describe('documented null results', () => {
  function documented(comment: string): string[] {
    const body = `${comment}\n  String find(String key) { return key; }\n  int use() { return find("a").length(); }`;
    return reported({ 'Sample.java': sample(body) });
  }

  it('reads the return tag of a comment', () => {
    expect(documented('/** @return null if absent */')).toHaveLength(1);
  });

  it('ignores a javadoc comment that is never closed', () => {
    expect(documented('/** @return null if absent')).toEqual([]);
  });

  it('ends the return tag at a following tag written with a doubled asterisk', () => {
    expect(documented('/**\n * @return the name\n ** @param key null if absent\n */')).toEqual([]);
  });

  it('finds nothing in a comment without a return tag', () => {
    expect(documented('/** Null if absent. */')).toEqual([]);
  });
});
