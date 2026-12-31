import { describe, expect, it } from 'vitest';
import { checkedTypescriptApi } from '../../typescript-api/lazy-typescript-api.mts';
import { typescriptApi } from './typescript-program.mts';

describe('the TypeScript API of the typed adapters', () => {
  it('loads the selected TypeScript API', () => {
    expect(typeof typescriptApi().createSourceFile).toBe('function');
  });

  it('refuses an API that does not load', () => {
    expect(() => checkedTypescriptApi({})).toThrow('The selected TypeScript API does not load');
  });
});
