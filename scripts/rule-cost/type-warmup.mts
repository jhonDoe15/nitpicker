import { readFileSync } from 'node:fs';
import tseslint from 'typescript-eslint';
import type ts from 'typescript';

// The parser's own return type is untyped in ESLint's Linter.Parser, so name the part used here.
export function parseTyped(
  code: string,
  options: WarmParserOptions & { filePath: string; range: true; loc: true },
): { services: { program: ts.Program | null | undefined } } {
  return (
    tseslint.parser as unknown as { parseForESLint: typeof parseTyped }
  ).parseForESLint(code, options);
}

export interface WarmParserOptions {
  project: string;
  tsconfigRootDir: string;
}

// The first type-aware rule otherwise pays for type resolution, which makes it look costlier than its logic.
export function warmTypes(
  files: readonly string[],
  parserOptions: WarmParserOptions,
): { program: ts.Program; ms: number } {
  const start = performance.now();
  const [first] = files;
  if (first === undefined) {
    throw new Error('warmTypes needs at least one file to build the type program from');
  }
  const { services } = parseTyped(readFileSync(first, 'utf8'), {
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
    if (source !== undefined) program.getSemanticDiagnostics(source);
  }
  return { program, ms: performance.now() - start };
}
