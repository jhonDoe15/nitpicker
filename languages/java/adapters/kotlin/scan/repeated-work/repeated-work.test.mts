import { describe, expect, it } from 'vitest';
import { foundRuleLines } from '../typed/test-support/scan-found.mts';
import type { Check, Ruled } from '../typed/scan-shapes.mts';
import { constantLookups } from './constant-lookups.mts';
import { repeatedCalls } from './repeated-calls.mts';
import { kotlinSourceRules } from './repeated-work.mts';

type Case = [name: string, lines: readonly string[], line?: number];

function inClass(lines: readonly string[]): string {
  return ['class Handlers {', ...lines, '}', ''].join('\n');
}

function checksCases(check: Check<Ruled>, rule: string, cases: readonly Case[]): void {
  it.each(cases)('%s', (_name, lines, line) => {
    expect(foundRuleLines(check, inClass(lines))).toEqual(line === undefined ? [] : [[rule, line]]);
  });
}

describe('repeated work rules', () => {
  it('run both checks on main sources, each with its message', () => {
    expect([kotlinSourceRules.main, Object.keys(kotlinSourceRules.messages).toSorted()]).toEqual([
      [constantLookups, repeatedCalls],
      ['ConstantLookupInLoop', 'RepeatedCall'],
    ]);
  });
});

describe('ConstantLookupInLoop', () => {
  checksCases(constantLookups, 'ConstantLookupInLoop', [
    [
      'flags getMethod in a for loop',
      [
        'fun f(xs: List<String>) {',
        '  for (x in xs) {',
        '    val m = Handler::class.java.getMethod("run", String::class.java)',
        '  }',
        '}',
      ],
      4,
    ],
    [
      'flags getDeclaredField in the innermost of nested loops',
      [
        'fun f(xs: List<String>) {',
        '  for (x in xs) {',
        '    xs.forEach { y ->',
        '      val field = Handler::class.java.getDeclaredField("name")',
        '    }',
        '  }',
        '}',
      ],
      5,
    ],
    [
      'flags getField in a for loop inside a lambda',
      [
        'fun f(xs: List<String>) {',
        '  xs.forEach { y ->',
        '    for (x in xs) {',
        '      val field = Handler::class.java.getField("name")',
        '    }',
        '  }',
        '}',
      ],
      5,
    ],
    [
      'flags a lookup in a lambda of a property initializer',
      ['  val all = names.map { Class.forName("a.B") }'],
      2,
    ],
    [
      'flags Class.forName in a while loop',
      ['fun f() {', '  while (more()) {', '    val c = Class.forName("a.B")', '  }', '}'],
      4,
    ],
    [
      'allows a lookup outside any loop',
      ['fun f() {', '  val m = Handler::class.java.getMethod("run")', '}'],
    ],
    [
      'allows a variable argument',
      [
        'fun f(xs: List<String>) {',
        '  for (x in xs) {',
        '    Handler::class.java.getMethod(x)',
        '  }',
        '}',
      ],
    ],
    [
      'allows a template argument',
      [
        'fun f(xs: List<String>) {',
        '  for (n in xs) {',
        '    Handler::class.java.getMethod("$n")',
        '  }',
        '}',
      ],
    ],
    [
      'allows Class.forName with a class loader',
      ['fun f() {', '  while (more()) {', '    Class.forName("a.B", true, loader)', '  }', '}'],
    ],
    [
      'allows a receiver of javaClass',
      [
        'fun f(xs: List<String>, o: Any) {',
        '  for (x in xs) {',
        '    o.javaClass.getMethod("run")',
        '  }',
        '}',
      ],
    ],
    [
      'allows a loop over a list written in place',
      [
        'fun f() {',
        '  for (n in listOf("a", "b")) {',
        '    val m = Handler::class.java.getMethod("run")',
        '  }',
        '}',
      ],
    ],
  ]);
});

describe('RepeatedCall', () => {
  checksCases(repeatedCalls, 'RepeatedCall', [
    [
      'flags a chain that tests then uses',
      [
        'fun f(key: String): Boolean {',
        '  return resolve(key) != null && resolve(key)!!.size > 0',
        '}',
      ],
      3,
    ],
    [
      'flags an if that tests then uses in its block',
      ['fun f(id: Int) {', '  if (find(id) != null) {', '    use(find(id))', '  }', '}'],
      4,
    ],
    [
      'flags an isEmpty test then use in the else branch',
      [
        'fun f(id: Int) {',
        '  if (lookup(id).isEmpty()) {',
        '    skip()',
        '  } else {',
        '    use(lookup(id))',
        '  }',
        '}',
      ],
      6,
    ],
    [
      'flags a chain that continues inside an if condition',
      ['fun f(id: Int) {', '  if (find(id) != null && find(id)!!.ok) {', '    skip()', '  }', '}'],
      3,
    ],
    [
      'flags a use in an if branch without braces',
      ['fun f(id: Int) {', '  if (find(id) != null) use(find(id))', '}'],
      3,
    ],
    [
      'allows different arguments',
      [
        'fun f(a: String, b: String): Boolean {',
        '  return resolve(a) != null && resolve(b)!!.size > 0',
        '}',
      ],
    ],
    [
      'allows a name outside the list',
      ['fun f(key: String): Boolean {', '  return get(key) != null && get(key)!!.size > 0', '}'],
    ],
    [
      'allows an argument that contains a call',
      [
        'fun f(key: String): Boolean {',
        '  return resolve(trim(key)) != null && resolve(trim(key))!!.size > 0',
        '}',
      ],
    ],
    [
      'allows a test of a member of the result',
      ['fun f(key: String) {', '  val ok = resolve(key).size != null && resolve(key) != null', '}'],
    ],
    [
      'allows a call whose result is called again',
      ['fun f(key: String) {', '  val ok = resolve(key)(0) != null && resolve(key)(0)!!.ok', '}'],
    ],
    [
      'allows a test that nothing continues',
      ['fun f(key: String) {', '  val ok = resolve(key) != null', '  use(resolve(key))', '}'],
    ],
    [
      'allows a repeat outside the guarded region',
      [
        'fun f(id: Int) {',
        '  if (find(id) != null) {',
        '    skip()',
        '  }',
        '  use(find(id))',
        '}',
      ],
    ],
  ]);
});
