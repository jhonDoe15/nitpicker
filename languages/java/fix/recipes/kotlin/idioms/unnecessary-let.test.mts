import { describe, expect, it } from 'vitest';
import { applyRecipe, plannedLines } from '../test-support/apply-recipe.mts';
import { unnecessaryLetRecipe } from './unnecessary-let.mts';

const fix = (text: string): string => applyRecipe(unnecessaryLetRecipe, text);

describe('unnecessaryLetRecipe', () => {
  it.each([
    ['val a = x.let { it.size }', 'val a = x.size'],
    ['val a = x?.let { it.plus(1) }', 'val a = x?.plus(1)'],
    ['val a = x.let { it?.name }', 'val a = x?.name'],
    ['val a = x.let { it.name.length }', 'val a = x.name.length'],
    ['val a = x.let { it.name!! }', 'val a = x.name!!'],
    ['val a = x?.let { it.name }', 'val a = x?.name'],
    ['val a = x?.let { it.item(1, 2) }', 'val a = x?.item(1, 2)'],
    ['val a = this.user.let { it.name() }', 'val a = this.user.name()'],
    ['x.let { print(it) }', 'print(x)'],
    ['x.let { log.print(it) }', 'log.print(x)'],
    ['val a = x.let { it.plus(2) }.toString()', 'val a = x.plus(2).toString()'],
  ])('rewrites %s', (before, after) => {
    expect(fix(`${before}\n`)).toBe(`${after}\n`);
  });
  it('reports the line of the receiver', () => {
    expect(plannedLines(unnecessaryLetRecipe, 'fun f() {\n    x.let { it.a }\n}\n')).toEqual([2]);
  });
  it.each([
    'val a = x.let { it.plus(it) }',
    'val a = x.let { it.map { y -> y } }',
    'val a = x.let { it + 1 }',
    'val a = x.let { foo(it, 1) }',
    'val a = x?.let { print(it) }',
    'val a = x.let { y -> y.size }',
    'val a = x.let { val y = it.size; y }',
    'val a = f().let { it.size }',
    'val a = x.let { it.size > 1 }',
    'val a = x?.let { it.name.length }',
    'val a = x?.let { it.name.describe() }',
    'val a = x?.let { it.name!! }',
    'val a = x?.let { it.name.isNullOrBlank() }',
    'val a = x?.let { it.name.orEmpty() }',
    'val a = x?.let { it.items[0] }',
    'val a = x?.let { it.make()() }',
    'val a = h.items.let { sink.take(it) }',
    'val a = h.a.let { holder.sink.take(it) }',
  ])('declines %s', (text) => {
    expect(fix(`${text}\n`)).toBe(`${text}\n`);
  });
});

describe('unnecessaryLetRecipe on unfinished code', () => {
  it('keeps a let whose lambda is never closed', () => {
    const open = 'fun f() { x.let { it.c\n';
    expect(fix(open)).toBe(open);
  });
});
