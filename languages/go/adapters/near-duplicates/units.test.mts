import { beforeAll, describe, expect, it } from 'vitest';
import { goProjectUnits } from './project-units.mts';
import { type GoParse, goParser, inPackage } from './test-support/parse-go.mts';
import { bodyOf, childAt, outline, statements } from './test-support/outline.mts';
import type { Parser } from 'web-tree-sitter';
import type { ShapeNode } from '../../../../shared/near-duplicates/tree-sitter/shape-types.mts';
import type { GoUnit } from './types/go-types.mts';
import { textOf } from '../../../../shared/values/readers.mts';

type NameNode = ShapeNode & { readonly addressTaken?: true };

let parse: GoParse;
let parser: Parser;

beforeAll(async () => {
  parse = await goParser();
  ({ parser } = parse);
});

function unitNamed(text: string, name: string): GoUnit {
  const found = parse(text).find((unit) => unit.name === name);
  if (found === undefined) {
    throw new TypeError(`no unit named ${name}`);
  }
  return found;
}

function names(tree: ShapeNode): NameNode[] {
  const pending = [tree];
  for (const node of pending) {
    pending.push(...node.children);
  }
  return pending.filter((node) => node.kind === 'name');
}

describe('Go units for the shared engine', () => {
  it('labels functions and methods with their parameter types and keeps repeats apart', () => {
    const text = inPackage(
      'func Sum(a, b int, rest ...string) (int, error) { return 0, nil }',
      'func (s *Server) Handle(w Writer) {}',
      'func init() { setup() }',
      'func init() { other() }',
      'func skipped(a int)',
    );

    expect(parse(text).map(({ name, final }) => [name, final])).toEqual([
      ['Sum(int,int,...string)', false],
      ['Server.Handle(Writer)', false],
      ['init()', true],
      ['init()#2', true],
    ]);
  });

  it('gives a function its result type, its parameters with the receiver first and a body', () => {
    const unit = unitNamed(
      inPackage('func (s *Server) Get(id int) (int, error) { return id, nil }'),
      'Server.Get(int)',
    );

    expect(outline(childAt(unit.tree, 0))).toBe('type:int,error');
    expect(outline(childAt(unit.tree, 1))).toBe(
      'parameters(parameter(type:*Server name:s) parameter(type:int name:id))',
    );
  });

  it('turns if, else if and an init statement into the shapes the engine reads', () => {
    const unit = unitNamed(
      inPackage(
        'func f(a int, err error) int {',
        '\tif v := g(); v > 0 && err != nil {',
        '\t\treturn 1',
        '\t} else if a == 2 {',
        '\t\ta = 5',
        '\t}',
        '\treturn 0',
        '}',
      ),
      'f(int,error)',
    );

    expect(statements(unit)).toEqual([
      'block(declare(none name:v call(name:g)) if(binary:&&(binary:>(name:v literal:0) binary:!=(name:err literal:null)) block(return(literal:1)) block(if(binary:==(name:a literal:2) block(evaluate(assign:=(name:a literal:5))) none))))',
      'return(literal:0)',
    ]);
  });

  it('numbers variables declared again in an inner scope so that a guard on one never covers the other', () => {
    const unit = unitNamed(
      inPackage(
        'func f(err error) {',
        '\tif err := g(); err != nil {',
        '\t\treturn',
        '\t}',
        '\tv, err := h()',
        '\tuse(v, err)',
        '}',
      ),
      'f(error)',
    );
    const errs = names(bodyOf(unit))
      .filter(({ text }) => text === 'err')
      .map(({ start, value }) => `${String(start)}:${textOf(value)}`);

    expect(errs.toSorted()).toEqual(['4:err#1', '4:err#1', '7:err', '8:err']);
  });

  it('declares := variables with an integer type where the value is one, and splits multiple results', () => {
    const unit = unitNamed(
      inPackage(
        'func f(xs []int) {',
        "\tn, r := len(xs), 'a'",
        '\tvar u uint8 = 7',
        '\tv, ok := lookup(xs)',
        '\tvar a, b = 1, 2',
        '}',
      ),
      'f([]int)',
    );

    expect(statements(unit)).toEqual([
      'declare(type:int name:n call(name:len name:xs))',
      "declare(type:rune name:r literal:'a')",
      'declare(type:uint8 name:u literal:7)',
      'declare(none name:v none)',
      'declare(none name:ok none)',
      'evaluate(assign:=(expression:tuple(name:v name:ok) call(name:lookup name:xs)))',
      'declare(type:int name:a literal:1)',
      'declare(type:int name:b literal:2)',
    ]);
  });

  it('writes every Go integer form as the number it is', () => {
    const unit = unitNamed(
      inPackage('func f() { use(0x1F, 1_000, 0o17, 0b101, 017, 0XfF, 1e3, nil, true) }'),
      'f()',
    );
    const call = childAt(childAt(bodyOf(unit), 0), 0);

    expect(
      call.children.slice(1).map(({ literal, value }) => `${textOf(literal)}:${textOf(value)}`),
    ).toEqual([
      'number:0x1f',
      'number:1000',
      'number:0o17',
      'number:0b101',
      'number:017',
      'number:0xff',
      'number:1e3',
      'null:null',
      'boolean:true',
    ]);
  });

  it('uses the loop shapes of the other languages', () => {
    const unit = unitNamed(
      inPackage(
        'func f(xs []int, n int) {',
        '\tfor i := 0; i < n; i++ {',
        '\t}',
        '\tfor n < 3 {',
        '\t}',
        '\tfor {',
        '\t\tbreak',
        '\t}',
        '\tfor k, v := range xs {',
        '\t\tuse(k, v)',
        '\t}',
        '}',
      ),
      'f([]int,int)',
    );

    expect(statements(unit)).toEqual([
      'for(block(declare(type:int name:i literal:0)) binary:<(name:i name:n) block(evaluate(update:postfix++(name:i))) block)',
      'while(binary:<(name:n literal:3) block)',
      'for(block none block block(break))',
      'foreach(none expression:tuple(name:k name:v) name:xs block(evaluate(call(name:use name:k name:v))))',
    ]);
  });

  it('qualifies package-level names by directory and imports by path, and leaves builtins alone', () => {
    const units = goProjectUnits(parser, [
      {
        file: 'a/x.go',
        text: 'package a\nimport (\n\t"strings"\n\tstr "fmt"\n)\nfunc f(s string) { helper(s, len(s), strings.ToUpper(s), str.Sprint(s)) }',
      },
      { file: 'a/h.go', text: 'package a\nfunc helper(s string, n int, a, b string) {}' },
    ]);
    const callee = (unit: GoUnit): string[] => names(unit.tree).map(({ value }) => textOf(value));

    const seen = [...new Set(units.slice(0, 1).flatMap(callee))].toSorted((left, right) =>
      left.localeCompare(right),
    );

    expect(seen).toEqual(['a#helper', 'fmt', 'len', 's', 'strings']);
  });

  it('marks a name whose address is taken or that a method is called on', () => {
    const unit = unitNamed(
      inPackage(
        'func f(n, m int, c Counter, d *Counter) {',
        '	p := &n',
        '	c.Inc()',
        '	d.Inc()',
        '	use(p, m)',
        '}',
      ),
      'f(int,int,Counter,*Counter)',
    );
    const marked = new Set(
      names(unit.tree)
        .filter(({ addressTaken }) => addressTaken === true)
        .map(({ value }) => textOf(value)),
    );

    expect([...marked].toSorted((left, right) => left.localeCompare(right))).toEqual(['c', 'n']);
  });

  it('binds what a select case receives, whether it declares or assigns', () => {
    const unit = unitNamed(
      inPackage(
        [
          'func wait(ch chan int, v int) {',
          'select {',
          'case v = <-ch:',
          'case w := <-ch:',
          'case ch <- 1:',
          '}',
          '}',
        ].join('\n'),
      ),
      'wait(chan int,int)',
    );

    expect(statements(unit)).toEqual([
      'statement:select(none ' +
        'statement:case(call(name:<-recv name:ch) block(evaluate(assign:=(name:v expression:received)))) ' +
        'statement:case(call(name:<-recv name:ch) block(declare(none name:w none))) ' +
        'statement:case(call(name:<-send name:ch literal:1) block))',
    ]);
  });

  it('keeps a switch that breaks or falls through apart from a chain of cases', () => {
    const unit = unitNamed(
      inPackage(
        [
          'func pick(n int) {',
          'switch {',
          'case n > 0:',
          'break',
          '}',
          'switch n {',
          'case 1:',
          'fallthrough',
          'case 2:',
          '}',
          '}',
        ].join('\n'),
      ),
      'pick(int)',
    );

    expect(statements(unit)).toEqual([
      'statement:switch(literal:true statement:rule(statement:label(binary:>(name:n literal:0)) block(break)))',
      'statement:switch(name:n statement:case(statement:label(literal:1) block(statement:fallthrough)) ' +
        'statement:case(statement:label(literal:2) block))',
    ]);
  });

  it('declares the alias of a type switch from its subject, with a default arm', () => {
    const unit = unitNamed(
      inPackage(
        [
          'func kind(a any) {',
          'switch x := a.(type) {',
          'case int, string:',
          'use(x)',
          'default:',
          '}',
          '}',
        ].join('\n'),
      ),
      'kind(any)',
    );

    expect(statements(unit)).toEqual([
      'block(declare(none name:x name:a) statement:type-switch(name:a ' +
        'statement:case(type:int type:string block(evaluate(call(name:use name:x)))) statement:else(block)))',
    ]);
  });

  it('skips a function with a goto or a syntax error', () => {
    const text = inPackage(
      'func jump(n int) {',
      'again:',
      '\tif n > 0 {',
      '\t\tgoto again',
      '\t}',
      '}',
      'func fine(n int) {}',
      'func broken(n int) { if n > 0 { return }',
    );

    expect(parse(text).map(({ name }) => name)).toEqual(['fine(int)']);
  });
});

describe('less common Go shapes', () => {
  it.each([
    [
      'unnamed parameters',
      'func F(int, string) { return }',
      'function(none parameters(parameter(type:int name:_) parameter(type:string name:_)) block(return(none)))',
    ],
    [
      'declarations from one call, without a value and of several names',
      'func F() { var a, b = g(); var c int; var d, e int = 1, 2 }',
      'function(none parameters block(declare(none name:a none) declare(none name:b none) evaluate(assign:=(expression:tuple(name:a name:b) call(name:g))) declare(type:int name:c none) declare(type:int name:d literal:1) declare(type:int name:e literal:2)))',
    ],
    [
      'a loop without a head',
      'func F() { for {} }',
      'function(none parameters block(for(block none block block)))',
    ],
    [
      'a loop without a condition',
      'func F() { for i := 0; ; i++ {} }',
      'function(none parameters block(for(block(declare(type:int name:i literal:0)) none block(evaluate(update:postfix++(name:i))) block)))',
    ],
    [
      'a range without variables',
      'func F(xs []int) { for range xs { g() } }',
      'function(none parameters(parameter(type:[]int name:xs)) block(foreach(none none name:xs block(evaluate(call(name:g))))))',
    ],
    [
      'every way a select receives',
      'func F(ch chan int) { select { case <-ch: g(); case v = <-ch: g(); case v := <-ch: h(v); default: } }',
      'function(none parameters(parameter(type:chan int name:ch)) block(statement:select(none statement:case(call(name:<-recv name:ch) block(evaluate(call(name:g)))) statement:case(call(name:<-recv name:ch) block(evaluate(assign:=(name:v expression:received)) evaluate(call(name:g)))) statement:case(call(name:<-recv name:ch) block(declare(none name:v none) evaluate(call(name:h name:v)))) statement:case(literal:default block))))',
    ],
    [
      'a type switch that binds no name',
      'func F(x any) { switch x.(type) { case int: g() ; default: } }',
      'function(none parameters(parameter(type:any name:x)) block(block(statement:type-switch(name:x statement:case(type:int block(evaluate(call(name:g)))) statement:else(block)))))',
    ],
    [
      'a break of a loop inside a switch case',
      'func F(n int) { switch { case n > 0: for { break }; case n < 0: } }',
      'function(none parameters(parameter(type:int name:n)) block(statement:when(none statement:case(binary:>(name:n literal:0) block(for(block none block block(break)))) statement:case(binary:<(name:n literal:0) block))))',
    ],
    [
      'addresses of parts of a value',
      'func F() { p := &s[0]; q := &(t); r := &u.f; w := &f().x; g(p, q, r, w) }',
      'function(none parameters block(declare(none name:p expression:address(index(name:s literal:0))) declare(none name:q expression:address(name:t)) declare(none name:r expression:address(member:f(name:u))) declare(none name:w expression:address(member:x(call(name:f)))) evaluate(call(name:g name:p name:q name:r name:w))))',
    ],
    [
      'a redeclared name beside a new one',
      'func F() { a, b := g(); a, c := g(); h(a, b, c) }',
      'function(none parameters block(declare(none name:a none) declare(none name:b none) evaluate(assign:=(expression:tuple(name:a name:b) call(name:g))) declare(none name:c none) evaluate(assign:=(expression:tuple(name:a name:c) call(name:g))) evaluate(call(name:h name:a name:b name:c))))',
    ],
    [
      'a switch with no subject and a default',
      'func F(n int) { switch { case n > 0: g(); default: h() } }',
      'function(none parameters(parameter(type:int name:n)) block(statement:when(none statement:case(binary:>(name:n literal:0) block(evaluate(call(name:g)))) statement:else(block(evaluate(call(name:h)))))))',
    ],
    [
      'a three-part loop without its first and last part',
      'func F(n int) { for ; n > 0; { g() } }',
      'function(none parameters(parameter(type:int name:n)) block(for(block binary:>(name:n literal:0) block block(evaluate(call(name:g))))))',
    ],
    [
      'named results',
      'func F() (a, b int) { return }',
      'function(type:int,int parameters block(return(none)))',
    ],
  ])('shapes %s', (_name, source, expected) => {
    expect(parse(inPackage(source)).map((unit) => outline(unit.tree))).toEqual([expected]);
  });

  it('reads grouped declarations and imports that bind no name', () => {
    const units = parse(
      inPackage(
        'import ( _ "embed"; . "math"; "example.com/shop/v2" )',
        'var ( limit = 1; other = 2 )',
        'func F() { shop.Add(limit, other) }',
      ),
    );
    expect(units.map((unit) => statements(unit))).toEqual([
      ['evaluate(call(member:Add(name:example.com/shop/v2) name:pkg#limit name:pkg#other))'],
    ]);
  });
});
