import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../../../shared/test-support/temp-projects.mts';
import { typecheckServed } from './served-typecheck.mts';

const projectWith = useTempProjects('nitpicker-served-typecheck-');

describe('a project the typed check serves', () => {
  it('is one with its own tsconfig the compiler options of which TypeScript 7 accepts', () => {
    const root = projectWith({ 'tsconfig.json': '{ "compilerOptions": { "strict": true } }' });

    expect(typecheckServed(root)).toBe(true);
  });

  it('is not one without any tsconfig of its own or above it', () => {
    const root = projectWith({ 'src/index.ts': 'export const one = 1;\n' });

    expect(typecheckServed(root)).toBe(false);
  });
});
