import type { LintCompiler } from '../../typed/lint-plan.mts';

const DEFAULT_LEVEL = '8';
const LEVEL_OPTIONS = ['-source', '--source', '-target', '--target', '--release'];
const SAFE_FLAGS = new Set(['-parameters', '-g', '-verbose', '-Xmaxwarns', '-Xmaxerrs']);
const SAFE_PREFIXES = ['-g:', '-A', '-Xpkginfo:'];

function valueOf(args: readonly string[], names: readonly string[]): string | undefined {
  return args
    .flatMap((arg, index) =>
      names.flatMap((name) => {
        if (arg === name) {
          return args.slice(index + 1, index + 2);
        }
        return arg.startsWith(`${name}=`) ? [arg.slice(name.length + 1)] : [];
      }),
    )
    .at(-1);
}

function level(value: string): string {
  return value.replace(/^1\./u, '');
}

/** The engine's `--release` or `--source` option for the language level javac compiles at. */
export function engineLevel(compiler: LintCompiler): string[] {
  const release = compiler.release ?? valueOf(compiler.args, ['--release']);
  if (release !== undefined) {
    return ['--release', level(release)];
  }
  const source =
    valueOf(compiler.args, ['-source', '--source']) ?? compiler.source ?? DEFAULT_LEVEL;
  return ['--source', level(source)];
}

function safe(arg: string): boolean {
  return (
    SAFE_FLAGS.has(arg) ||
    SAFE_PREFIXES.some((prefix) => arg.startsWith(prefix)) ||
    LEVEL_OPTIONS.some((name) => arg.startsWith(`${name}=`))
  );
}

/** The first compiler option, of those the lint compile keeps, that the engine does not model. */
export function unsupportedArgument(args: readonly string[]): string | undefined {
  const levels = new Set(
    args.flatMap((arg, index) => (LEVEL_OPTIONS.includes(arg) ? [index, index + 1] : [])),
  );
  return args.find((arg, index) => !levels.has(index) && !safe(arg));
}
