import { createRequire } from 'node:module';
import path from 'node:path';
import { fetchedBuild } from './static-build.mts';
import { probeBinary } from './probe.mts';
import { noteReplacedTool } from './replaced-tool-notice.mts';
import { resolveTool } from '../tool-resolution.mts';
import { isFile } from '../../../shared/filesystem.mts';
import { fieldOf } from '../../../shared/values/readers.mts';

const TOOL = 'jscpd';
const WINDOWS = process.platform === 'win32';
const EXECUTABLE = WINDOWS ? 'jscpd.exe' : 'jscpd';

export function jscpdPackages(platform: string, arch: string, glibc: boolean): readonly string[] {
  if (platform === 'linux') {
    const musl = `jscpd-linux-${arch}-musl`;
    return glibc ? [`jscpd-linux-${arch}-gnu`, musl] : [musl];
  }
  return [platform === 'win32' ? `jscpd-windows-${arch}-msvc` : `jscpd-${platform}-${arch}`];
}

function hasGlibc(): boolean {
  const report: unknown = process.report.getReport();
  const header = fieldOf(report, 'header');
  return fieldOf(header, 'glibcVersionRuntime') !== undefined;
}

function installedBinary(root: string, name: string): string | undefined {
  try {
    const manifest = createRequire(path.join(root, 'package.json')).resolve(`${name}/package.json`);
    const file = path.join(path.dirname(manifest), 'bin', EXECUTABLE);
    return isFile(file) ? file : undefined;
  } catch {
    return undefined;
  }
}

type Failure = { readonly name: string; readonly reason: string };

export function usableJscpdBinary(
  packages: readonly string[],
  locate: (name: string) => string | undefined,
): { readonly file: string; readonly failures: readonly Failure[] } {
  const failures: Failure[] = [];
  for (const name of packages) {
    const file = locate(name);
    if (file === undefined) {
      continue;
    }
    const probe = probeBinary(file);
    if (probe.usable) {
      return { file, failures };
    }
    failures.push({ name, reason: probe.reason });
  }
  const named =
    failures.length === 0
      ? `no ${packages.join(' or ')} build is installed`
      : failures.map(({ name, reason }) => `${name}: ${reason}`).join('; ');
  throw new Error(`jscpd cannot start (${named})`);
}

export function jscpdBinary(): string {
  const { root, version } = resolveTool(TOOL);
  const packages = jscpdPackages(process.platform, process.arch, hasGlibc());
  const { file, failures } = usableJscpdBinary(
    packages,
    (name) =>
      installedBinary(root, name) ??
      (name.endsWith('-musl') ? fetchedBuild(name, version, `bin/${EXECUTABLE}`) : undefined),
  );
  for (const { name, reason } of failures) {
    noteReplacedTool(`jscpd (${name})`, reason, 'the static musl build');
  }
  return file;
}
