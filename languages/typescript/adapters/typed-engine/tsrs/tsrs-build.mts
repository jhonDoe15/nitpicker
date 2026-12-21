import { type Libc } from '../../../../../core/tooling/native-binary/libc.mts';
import { probeBinary } from '../../../../../core/tooling/native-binary/probe.mts';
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

function noteReplaced(failures: readonly Failure[], name: string): void {
  for (const failure of failures) {
    noteReplacedTool(failure.tool, failure.reason, name);
  }
}

export function resolveTsrs(
  packages: readonly string[],
  locate: TsrsLocator,
  tool = 'tsrs',
): TsrsResolution {
  const failures: Failure[] = [];
  for (const name of packages) {
    const file = locate(name);
    if (file === undefined) {
      continue;
    }
    const probe = probeBinary(file);
    if (probe.usable) {
      noteReplaced(failures, name);
      return { file, failure: undefined };
    }
    failures.push({ tool: `${tool} (${name})`, reason: probe.reason });
  }
  return { file: undefined, failure: failures[0] };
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
