import type { LintCompiler } from '../../typed/lint-plan.mts';

const DEFAULT_LEVEL = '8';
const RELEASE = '--release';
const SOURCE = '--source';
const LEVEL_OPTIONS = ['-source', SOURCE, '-target', '--target', RELEASE];
const SAFE_FLAGS = new Set(['-parameters', '-g', '-verbose', '-Xmaxwarns', '-Xmaxerrs']);
const SAFE_PREFIXES = ['-g:', '-A', '-Xpkginfo:', '--should-stop=ifError='];

function valueOf(args: readonly string[], names: readonly string[]): string | undefined {
  let value: string | undefined;
  for (const [index, arg] of args.entries()) {
    const name = names.find((candidate) => arg === candidate || arg.startsWith(`${candidate}=`));
    if (name !== undefined) {
      value = (arg === name ? args[index + 1] : arg.slice(name.length + 1)) ?? value;
    }
  }
  return value;
}

function level(value: string): string {
  return value.replace(/^1\./u, '');
}

export function engineLevel(compiler: LintCompiler): string[] {
  const release = compiler.release ?? valueOf(compiler.args, [RELEASE]);
  if (release !== undefined) {
    return [RELEASE, level(release)];
  }
  const source = valueOf(compiler.args, ['-source', SOURCE]) ?? compiler.source ?? DEFAULT_LEVEL;
  return [SOURCE, level(source)];
}

function safe(arg: string): boolean {
  return (
    SAFE_FLAGS.has(arg) ||
    SAFE_PREFIXES.some((prefix) => arg.startsWith(prefix)) ||
    LEVEL_OPTIONS.some((name) => arg.startsWith(`${name}=`))
  );
}

export function unsupportedArgument(args: readonly string[]): string | undefined {
  const levels = new Set(
    args.flatMap((arg, index) => (LEVEL_OPTIONS.includes(arg) ? [index, index + 1] : [])),
  );
  return args.find((arg, index) => !(levels.has(index) || safe(arg)));
}
