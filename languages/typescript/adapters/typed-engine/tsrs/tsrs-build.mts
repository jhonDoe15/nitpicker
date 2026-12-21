import { type Libc } from '../../../../../core/tooling/native-binary/libc.mts';
import { firstUsableBinary } from '../../../../../core/tooling/native-binary/probe.mts';
import { noteReplacedTool } from '../../../../../core/tooling/native-binary/replaced-tool-notice.mts';

type Failure = { readonly tool: string; readonly reason: string };

export type TsrsResolution = {
  readonly file: string | undefined;
  readonly failure: Failure | undefined;
};

export type TsrsLocator = (name: string) => string | undefined;

export function tsrsPackages(
  platform: string,
  arch: string,
  libc: Libc,
): readonly [string, ...string[]] {
  if (platform !== 'linux') {
    return [`@tsrs/${platform}-${arch}`];
  }
  const musl = `@tsrs/linux-${arch}-musl`;
  return libc === 'glibc' ? [`@tsrs/linux-${arch}-gnu`, musl] : [musl];
}

export function resolveTsrs(
  packages: readonly string[],
  locate: TsrsLocator,
  tool = 'tsrs',
): TsrsResolution {
  const { file, failures } = firstUsableBinary(packages, locate);
  const named = failures.map(({ name, reason }) => ({ tool: `${tool} (${name})`, reason }));
  if (file === undefined) {
    return { file, failure: named[0] };
  }
  const chosen = packages.find((name) => locate(name) === file) ?? '';
  for (const failure of named) {
    noteReplacedTool(failure.tool, failure.reason, chosen);
  }
  return { file, failure: undefined };
}

export function noteTsrsReplacedByTsgo(resolution: TsrsResolution): void {
  if (resolution.failure !== undefined) {
    noteReplacedTool(
      resolution.failure.tool,
      resolution.failure.reason,
      'tsgo, the TypeScript 7 compiler',
    );
  }
}
