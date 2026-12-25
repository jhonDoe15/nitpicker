import { beforeEach, expect, it } from 'vitest';

const named: string[] = [];
const looped: string[] = [];
const emptiedFirst: string[] = [];
const emptiedLast: string[] = [];

function reset() {
  named.length = 0;
}

beforeEach(reset);
beforeEach(() => {
  while (looped.length) looped.pop();
});

it('adds to what hooks empty', () => {
  named.push('a');
  looped.push('a');
  expect([named, looped]).toEqual([['a'], ['a']]);
});

it('adds to them again', () => {
  named.push('b');
  looped.push('b');
  expect([named, looped]).toEqual([['b'], ['b']]);
});

it('empties first', () => {
  emptiedFirst.length = 0;
  emptiedFirst.push('a');
  expect(emptiedFirst).toEqual(['a']);
});

it('empties first too', () => {
  emptiedFirst.splice(0);
  emptiedFirst.push('b');
  expect(emptiedFirst).toEqual(['b']);
});

it('empties at the end', () => {
  try {
    emptiedLast.push('a');
    expect(emptiedLast).toEqual(['a']);
  } finally {
    emptiedLast.length = 0;
  }
});

it('empties at the end too', () => {
  try {
    emptiedLast.push('b');
    expect(emptiedLast).toEqual(['b']);
  } finally {
    emptiedLast.length = 0;
  }
});

const calls: string[] = [];
const pending = { left: 0 };

function call(name: string): void {
  calls.push(name);
  pending.left -= 1;
}

it('clears before the helper records', () => {
  calls.length = 0;
  pending.left = 1;
  call('a');
  expect([calls, pending.left]).toEqual([['a'], 0]);
});

it('clears before the helper records again', () => {
  calls.length = 0;
  pending.left = 2;
  call('b');
  expect([calls, pending.left]).toEqual([['b'], 1]);
});

const linters = new Map<string, object>();

function linterOf(name: string): object {
  const known = linters.get(name);
  if (known !== undefined) {
    return known;
  }
  const made = {};
  linters.set(name, made);
  return made;
}

it('builds a linter', () => {
  expect(linterOf('a')).toBeDefined();
});

it('asks for it again', () => {
  expect(linterOf('a')).toBeDefined();
});
