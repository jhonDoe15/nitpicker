import { afterEach, describe, it } from 'vitest';

describe('hooks', () => {
  afterEach(() => {
    localStorage.clear();
    Object.assign(globalThis, {});
  });

  it('storage', () => {
    localStorage.setItem('k', 'v');
    globalThis.flag = true;
  });
});
