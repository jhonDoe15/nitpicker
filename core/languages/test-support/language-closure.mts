import { readFileSync } from 'node:fs';
import path from 'node:path';

const STATEMENT_END = /;|\n(?=(?:import|export)\s)/u;
const RUNTIME_STATEMENT = /^(?:import|export)\s(?!type\s)/u;
const RELATIVE_MODULE = /['"](\.[^'"]+\.m?ts)['"]$/u;
const LAZY_LANGUAGE = /^languages\/(?:java|python|go|rust)\/(?!catalog\/|descriptor\.mts$)/u;

function runtimeImportsOf(file: string): string[] {
  return readFileSync(file, 'utf8')
    .split(STATEMENT_END)
    .map((statement) => statement.trim())
    .filter((statement) => RUNTIME_STATEMENT.test(statement))
    .flatMap((statement) => RELATIVE_MODULE.exec(statement)?.slice(1, 2) ?? [])
    .map((specifier) => path.resolve(path.dirname(file), specifier));
}

/** The files that a module loads through static runtime imports, as paths relative to the package root. */
export function eagerFiles(packageRoot: string, start: string): string[] {
  const seen = new Set([path.resolve(packageRoot, start)]);
  for (const file of seen) {
    for (const target of runtimeImportsOf(file)) {
      seen.add(target);
    }
  }
  return [...seen].map((file) => path.relative(packageRoot, file).split(path.sep).join('/'));
}

/**
 * The Java, Python, Go and Rust files outside their catalogs and descriptors that a module loads
 * through static runtime imports, as paths relative to the package root. The language table loads the rest through
 * import(), which this does not follow, so a command that runs no such preset loads none of them.
 */
export function eagerLanguageFiles(packageRoot: string, start: string): string[] {
  return eagerFiles(packageRoot, start).filter((file) => LAZY_LANGUAGE.test(file));
}
