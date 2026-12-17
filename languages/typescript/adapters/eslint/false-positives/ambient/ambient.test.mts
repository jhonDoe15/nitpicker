import { expect, it } from 'vitest';
import { keptNeedles } from '../test-support/reports.mts';

it('keeps runtime namespaces alongside ambient augmentations', () => {
  const source = `export {};
declare namespace Express { interface Request { id: string } }
declare global { namespace App { interface State {} } }
export namespace Runtime { export const value = 1; }
`;
  const reports = ['declare namespace Express', 'global', 'namespace App', 'Runtime'].map(
    (needle) => ({ needle }),
  );
  expect(
    keptNeedles('src/app.ts', source, '@typescript-eslint/no-namespace', reports),
  ).toStrictEqual(['Runtime']);
});
