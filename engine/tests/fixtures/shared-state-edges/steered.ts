import { expect, it } from 'vitest';

declare function render(): string;

const state = { user: '' }; // shared
const mock = { user: '', role: '' };

it('steers the mock', () => {
  mock.user = 'ada';
  expect(render()).toBe(mock.user);
});

it('steers it again', () => {
  mock.user = 'bo';
  mock.role = 'admin';
  expect([render(), mock.role]).toEqual([mock.user, 'admin']);
});

it('writes a user', () => {
  state.user = 'ada';
});

it('reads what is left', () => {
  expect(render()).toBe(state.user);
});
