import { describe, it } from 'vitest';

describe('writes', () => {
  it('env and globals', () => {
    process.env.TOKEN = 'x';
    delete process.env.OTHER;
    globalThis.fetch = () => Promise.reject(new Error('no'));
    window['name'] = 'a';
    Object.defineProperty(globalThis, 'crypto', { value: {} });
    Object.assign(process.env, { A: '1' });
    Math.random = () => 0.5;
  });

  it('page state', () => {
    localStorage.setItem('a', 'b');
    sessionStorage.setItem('c', 'd');
    document.cookie = 'session=1';
    process.chdir('/tmp');
  });

  it('put back later in the body', () => {
    const previous = process.cwd();
    process.chdir('/tmp');
    process.chdir(previous);
    const old = document.cookie;
    document.cookie = 'a=b';
    document.cookie = old;
  });
});
