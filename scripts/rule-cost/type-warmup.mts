import { readFileSync } from 'node:fs';
import { parseForESLint } from '@typescript-eslint/parser';
import type ts from 'typescript';

export type WarmParserOptions = {
  project: string;
  tsconfigRootDir: string;
};

export function warmTypes(
  files: readonly string[],
  parserOptions: WarmParserOptions,
): { program: ts.Program; ms: number } {
  const start = performance.now();
  const [first] = files;
  if (first === undefined) {
    throw new Error('warmTypes needs at least one file to build the type program from');
  }
  const { services } = parseForESLint(readFileSync(first, 'utf8'), {
    filePath: first,
    ...parserOptions,
    range: true,
    loc: true,
  });
  const program = services.program;
  if (program === null || program === undefined) {
    throw new Error(`No type program was built for ${first}; check ${parserOptions.project}`);
  }
  for (const file of files) {
    const source = program.getSourceFile(file);
    if (source !== undefined) {
      program.getSemanticDiagnostics(source);
    }
  }
  return { program, ms: performance.now() - start };
}
