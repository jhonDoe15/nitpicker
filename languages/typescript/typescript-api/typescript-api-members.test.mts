import { expect, it } from 'vitest';
import { ts } from './typescript-api.mts';

it('describes a member of the TypeScript API as configurable, and a missing one as nothing', () => {
  expect(Object.getOwnPropertyDescriptor(ts, 'createSourceFile')?.configurable).toBe(true);
  expect(Object.getOwnPropertyDescriptor(ts, 'noSuchMemberOfTheApi')).toBeUndefined();
});
