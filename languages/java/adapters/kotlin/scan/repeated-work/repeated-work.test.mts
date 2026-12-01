import { describe, expect, it } from 'vitest';
import { type Check, type Ruled, lineOf, scanKotlinSource } from '../typed/typed-scan.mts';
import { kotlinSourceRules as untypedKotlinSourceRules } from './repeated-work.mts';

const kotlinSourceRules: { main: Check<Ruled>[] } = untypedKotlinSourceRules;

function found(body: string) {
  const source = `class Routes(private val routes: List<Route>) {\n${body}\n}\n`;
  const scanned = scanKotlinSource(source);
  return kotlinSourceRules.main
    .flatMap((rule) => rule(scanned))
    .map(({ rule, offset }) => [rule, lineOf(scanned, offset)]);
}

describe('ConstantLookupInLoop', () => {
  it.each([
    [
      'getMethod in a for loop',
      'fun f(xs: List<String>) {\n  for (x in xs) {\n    val m = Handler::class.java.getMethod("run", String::class.java)\n  }\n}',
      4,
    ],
    [
      'getDeclaredField in forEach',
      'fun f(xs: List<String>) {\n  xs.forEach { x ->\n    val field = Handler::class.java.getDeclaredField("name")\n  }\n}',
      4,
    ],
    [
      'Class.forName in a while loop',
      'fun f() {\n  while (more()) {\n    val c = Class.forName("a.B")\n  }\n}',
      4,
    ],
  ])('flags %s', (_name, body, line) => {
    expect(found(body)).toEqual([['ConstantLookupInLoop', line]]);
  });

  it.each([
    [
      'a lookup outside any loop',
      'fun f() {\n  val m = Handler::class.java.getMethod("run")\n}',
    ],
    [
      'an argument that is a variable',
      'fun f(xs: List<String>) {\n  for (x in xs) {\n    val m = Handler::class.java.getMethod(x)\n  }\n}',
    ],
    [
      'a template argument',
      'fun f(xs: List<String>) {\n  for (name in xs) {\n    val m = Handler::class.java.getMethod("$name")\n  }\n}',
    ],
    [
      'a receiver of javaClass',
      'fun f(xs: List<String>, obj: Any) {\n  for (x in xs) {\n    val m = obj.javaClass.getMethod("run")\n  }\n}',
    ],
    [
      'a loop over a list written in place',
      'fun f() {\n  for (n in listOf("a", "b")) {\n    val m = Handler::class.java.getMethod("run")\n  }\n}',
    ],
  ])('allows %s', (_name, body) => {
    expect(found(body)).toEqual([]);
  });
});

describe('RepeatedCall', () => {
  it.each([
    [
      'a chain that tests then uses',
      'fun f(key: String): Boolean {\n  return resolve(key) != null && resolve(key)!!.size > 0\n}',
      3,
    ],
    [
      'an if that tests then uses in its block',
      'fun f(id: Int) {\n  if (find(id) != null) {\n    use(find(id))\n  }\n}',
      4,
    ],
    [
      'an isEmpty test then use in the else branch',
      'fun f(id: Int) {\n  if (lookup(id).isEmpty()) {\n    skip()\n  } else {\n    use(lookup(id))\n  }\n}',
      6,
    ],
  ])('flags %s', (_name, body, line) => {
    expect(found(body)).toEqual([['RepeatedCall', line]]);
  });

  it.each([
    [
      'different arguments',
      'fun f(a: String, b: String): Boolean {\n  return resolve(a) != null && resolve(b)!!.size > 0\n}',
    ],
    [
      'a name outside the list',
      'fun f(key: String): Boolean {\n  return get(key) != null && get(key)!!.size > 0\n}',
    ],
    [
      'an argument that contains a call',
      'fun f(key: String): Boolean {\n  return resolve(trim(key)) != null && resolve(trim(key))!!.size > 0\n}',
    ],
    [
      'a repeat outside the guarded region',
      'fun f(id: Int) {\n  if (find(id) != null) {\n    skip()\n  }\n  use(find(id))\n}',
    ],
  ])('allows %s', (_name, body) => {
    expect(found(body)).toEqual([]);
  });
});
