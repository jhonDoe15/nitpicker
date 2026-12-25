import { afterAll, afterEach, beforeEach, expect, it, vi } from 'vitest';
import { mkdtempSync, rmSync } from 'node:fs';

declare function run(log: (line: string) => void): void;

const cleared: string[] = [];
const shortened: string[] = [];
const refilled = new Map<string, number>();
const folders: string[] = [];
const names = ['ada', 'bo'];
const settings = { retries: 2 } as const;
const onlyHere: string[] = [];
const filledOnce = new Map<string, number>();
const hoisted = vi.hoisted(() => ({ calls: [] as string[] }));

for (const name of names) filledOnce.set(name, name.length);

beforeEach(() => {
  cleared.length = 0;
  refilled.clear();
  refilled.set('start', 1);
  hoisted.calls.splice(0);
});

afterEach(() => {
  shortened.splice(0);
});

afterAll(() => {
  for (const folder of folders) rmSync(folder, { recursive: true });
});

it('writes what a hook empties', () => {
  run((line) => cleared.push(line));
  run((line) => shortened.push(line));
  refilled.set('end', 2);
  hoisted.calls.push('first');
  expect([cleared.length, shortened.length, refilled.size]).toEqual([1, 1, 2]);
});

it('reads what a hook empties', () => {
  expect([cleared.length, shortened.length, refilled.size]).toEqual([0, 0, 1]);
  expect(hoisted.calls).toEqual([]);
});

it('notes a folder to remove at the end', () => {
  folders.push(mkdtempSync('one-'));
  expect(names).toHaveLength(2);
});

it('notes another folder', () => {
  folders.push(mkdtempSync('two-'));
  expect(settings.retries).toBe(2);
});

it('is the only test that uses the list', () => {
  onlyHere.push('a');
  expect(onlyHere).toEqual(['a']);
  expect(filledOnce.size).toBe(2);
});

it('keeps its own list', () => {
  const lines: string[] = [];
  run((line) => lines.push(line));
  expect(lines.concat(names)).toHaveLength(3);
});
