import { describe, expect, it } from 'vitest';

declare function run(log: (line: string) => void): void;
declare function save(user: { name: string }): void;

const lines: string[] = []; // shared
const seen = new Set<string>(); // shared
const user = { name: 'ada', visits: 0 }; // shared
export const totals: Record<string, number> = {}; // shared

it('logs a line', () => {
  run((line) => lines.push(line));
  expect(lines).toHaveLength(1);
});

it('logs nothing else', () => {
  run((line) => lines.push(line));
  expect(lines).toEqual(['started']);
});

it('remembers a name', () => {
  seen.add('ada');
  expect(seen.size).toBe(1);
});

it('knows no name yet', () => {
  expect(seen.has('bo')).toBe(false);
});

it('counts a visit', () => {
  user.visits += 1;
  save(user);
  expect(user.visits).toBe(1);
});

it('starts without visits', () => {
  expect(user.visits).toBe(0);
});

it('adds a total', () => {
  totals['mail'] = 1;
  expect(totals).toEqual({ mail: 1 });
});

it('deletes a total', () => {
  delete totals['mail'];
  expect(totals).toEqual({});
});

describe('a suite', () => {
  const events = new Map<string, number>(); // shared

  function record(name: string): void {
    events.set(name, (events.get(name) ?? 0) + 1);
  }

  it('records once', () => {
    record('start');
    expect(events.get('start')).toBe(1);
  });

  it('records again', () => {
    record('start');
    expect(events.size).toBe(1);
  });
});
