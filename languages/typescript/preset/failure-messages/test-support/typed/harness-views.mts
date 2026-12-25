import { Linter } from 'eslint';

const linterClass: new (options?: { readonly cwd: string }) => {
  verify(code: string, config: unknown, options: { filename: string }): Linter.LintMessage[];
} = Linter;

export const linter = new linterClass();

export function linterIn(cwd: string): InstanceType<typeof linterClass> {
  return new linterClass({ cwd });
}
