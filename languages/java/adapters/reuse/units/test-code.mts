type ReadFile = {
  readonly file: string;
  readonly parsed: { readonly imports: readonly { readonly path: string }[] };
};

const BENCHMARK_LIBRARY = /^org\.openjdk\.jmh\./u;
const TEST_LIBRARY =
  /^(?:org\.(?:junit|testng|hamcrest|assertj|mockito)|junit\.framework|kotlin\.test|io\.(?:kotest|mockk)|spock)\./u;
const TEST_MODULE =
  /(?:^|[/._-])(?:test(?:s|ing|suite|kit)?|its?|e2e|perf|benchmarks?)(?:[._-][^/]*)?(?=\/(?:[^/]+\/)*src\/)/iu;

function isTestCode({ file, parsed: { imports } }: ReadFile): boolean {
  return (
    imports.some(({ path }) => BENCHMARK_LIBRARY.test(path)) ||
    (TEST_MODULE.test(file) && imports.some(({ path }) => TEST_LIBRARY.test(path)))
  );
}

export function testCodeOf(files: readonly ReadFile[]): Set<unknown> {
  return new Set(files.filter(isTestCode).map(({ file }) => file));
}
