import { createRequire } from 'node:module';
import path from 'node:path';
import { fetchedBuild } from './static-build.mts';
import { firstUsableBinary, type ProbeFailure } from './probe.mts';
import { type Libc, libcOfProcess } from './libc.mts';
import { noteReplacedTool } from './replaced-tool-notice.mts';
import { resolveTool } from '../tool-resolution.mts';
import { isFile } from '../../../shared/filesystem.mts';

const TOOL = 'jscpd';
const EXECUTABLE = executableOf(process.platform);
const LATER_BUILDS: ReadonlyMap<string, string> = new Map([['jscpd-linux-arm64-musl', '5.1.2']]);

export function executableOf(platform: string): string {
  return platform === 'win32' ? 'jscpd.exe' : 'jscpd';
}

export function jscpdPackages(platform: string, arch: string, libc: Libc): readonly string[] {
  if (platform === 'linux') {
    const musl = `jscpd-linux-${arch}-musl`;
    return libc === 'glibc' ? [`jscpd-linux-${arch}-gnu`, musl] : [musl];
  }
  return [platform === 'win32' ? `jscpd-windows-${arch}-msvc` : `jscpd-${platform}-${arch}`];
}

export function installedBinary(root: string, name: string): string | undefined {
  try {
    const manifest = createRequire(path.join(root, 'package.json')).resolve(`${name}/package.json`);
    const file = path.join(path.dirname(manifest), 'bin', EXECUTABLE);
    return isFile(file) ? file : undefined;
  } catch {
    return undefined;
  }
}

export function usableJscpdBinary(
  packages: readonly string[],
  locate: (name: string) => string | undefined,
): { readonly file: string; readonly failures: readonly ProbeFailure[] } {
  const { file, failures } = firstUsableBinary(packages, locate);
  if (file !== undefined) {
    return { file, failures };
  }
  const named =
    failures.length === 0
      ? `no ${packages.join(' or ')} build is installed`
      : failures.map(({ name, reason }) => `${name}: ${reason}`).join('; ');
  throw new Error(`jscpd cannot start (${named})`);
}

export function locatedJscpd(
  { root, version }: { readonly root: string; readonly version: string },
  fetch: typeof fetchedBuild = fetchedBuild,
  environment: Readonly<Record<string, string | undefined>> = {},
): (name: string) => string | undefined {
  return (name) =>
    installedBinary(root, name) ??
    (name.endsWith('-musl')
      ? fetch(
          {
            name,
            version: LATER_BUILDS.get(name) ?? version,
            executable: `bin/${EXECUTABLE}`,
          },
          environment,
        )
      : undefined);
}

export function jscpdBinary(
  environment: Readonly<Record<string, string | undefined>> = {},
): string {
  const { root, version } = resolveTool(TOOL);
  const packages = jscpdPackages(process.platform, process.arch, libcOfProcess());
  const { file, failures } = usableJscpdBinary(
    packages,
    locatedJscpd({ root, version }, fetchedBuild, environment),
  );
  for (const { name, reason } of failures) {
    noteReplacedTool(`jscpd (${name})`, reason, 'the static musl build');
  }
  return file;
}
