type TypeScriptConfig = { readonly options?: Record<string, unknown> } & Record<string, unknown>;
type TranspileOptions = { readonly tsConfig?: TypeScriptConfig } & Record<string, unknown>;
type Wrapper = {
  readonly transpile: (source: string, fileName?: string, options?: TranspileOptions) => string;
} & Record<string, unknown>;

type Patterns = readonly string[] | undefined;
type DirectoryRequest = [
  folder: string,
  extensions?: Patterns,
  excludes?: Patterns,
  includes?: Patterns,
  depth?: number,
];
export type ReadDirectory = (...request: DirectoryRequest) => string[];
type ListingCompiler = { readonly sys: { readonly readDirectory: ReadDirectory } };

const NEAR_DEPTH = 3;
const INPUT_NAME = 'nitpicker-transpile-input';

function usesJsx(flavor: string | undefined, tsConfig: TypeScriptConfig | undefined): boolean {
  const options = { ...(flavor === 'tsx' ? { jsx: 'react' } : {}), ...tsConfig?.options };
  return Boolean(options.jsx);
}

const INPUT_NAME_USES = new RegExp(`${INPUT_NAME}(_*)`, 'gu');

function freeName(source: string): string {
  const runs = Array.from(
    source.matchAll(INPUT_NAME_USES),
    ([use]) => use.length - INPUT_NAME.length,
  );
  return runs.length === 0
    ? INPUT_NAME
    : `${INPUT_NAME}${'_'.repeat(runs.reduce((longest, run) => Math.max(longest, run), 0) + 1)}`;
}

export function inputFileName(
  source: string,
  flavor: string | undefined,
  tsConfig: TypeScriptConfig | undefined,
): string {
  return `${freeName(source)}${usesJsx(flavor, tsConfig) ? '.tsx' : '.ts'}`;
}

export function withInputFileName(wrapper: Wrapper, flavor: string | undefined): Wrapper {
  return {
    ...wrapper,
    transpile: (source, fileName, options = {}) =>
      wrapper.transpile(source, fileName, {
        ...options,
        tsConfig: {
          ...options.tsConfig,
          fileName: inputFileName(source, flavor, options.tsConfig),
        },
      }),
  };
}

function namesCode(file: string): boolean {
  return !file.toLowerCase().endsWith('.json');
}

/**
 * The compiler for reading a config whose list of files only has to be empty or not: it lists the whole project only
 * when the top folders have no code.
 */
export function withNearListing<Compiler extends ListingCompiler>(
  compiler: Compiler | false,
): Compiler | false {
  if (compiler === false) {
    return compiler;
  }
  const { sys } = compiler;
  function readDirectory(...request: DirectoryRequest): string[] {
    const [folder, extensions, excludes, includes] = request;
    const near = sys.readDirectory(folder, extensions, excludes, includes, NEAR_DEPTH);
    return near.some(namesCode) ? near : sys.readDirectory(...request);
  }
  return { ...compiler, sys: { ...sys, readDirectory } };
}
