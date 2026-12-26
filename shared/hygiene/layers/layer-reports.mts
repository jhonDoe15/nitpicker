import { createHash } from 'node:crypto';
import { existsSync, readdirSync, readFileSync, realpathSync } from 'node:fs';
import path from 'node:path';
import { isStrictlyInside } from '../../filesystem.mts';
import { appendAll } from '../../lists/lists.mts';
import { childrenNamed, parseXml, type XmlElement } from '../../ingest/report-records.mts';
import { normalizeReportPath } from '../../ingest/paths/report-path.mts';
import { fieldOf, isPlainObject, parseJson } from '../../values/readers.mts';

export const TEST_LAYERS_VARIABLE = 'NITPICKER_TEST_LAYERS';
export const LAYERS = ['unit', 'integration', 'end-to-end'] as const;

export type Layer = (typeof LAYERS)[number];
type FileLines = { readonly measured: Set<number>; readonly ran: Set<number> };
export type LayerCoverage = Map<string, FileLines>;

type Hit = { readonly file: string; readonly line: number; readonly ran: boolean };

const REPORT_FILE = /\.(?:json|info|xml)$/u;

function reportFiles(folder: string): string[] {
  if (!existsSync(folder)) {
    return [];
  }
  return readdirSync(folder, { recursive: true, withFileTypes: true })
    .filter((entry) => entry.isFile() && REPORT_FILE.test(entry.name))
    .map((entry) => path.join(entry.parentPath, entry.name))
    .sort();
}

function istanbulHits(text: string): Hit[] {
  const report = parseJson(text);
  return Object.entries(isPlainObject(report) ? report : {}).flatMap(([file, record]) => {
    const statements = fieldOf(record, 'statementMap');
    const counts = fieldOf(record, 's');
    if (!(isPlainObject(statements) && isPlainObject(counts))) {
      return [];
    }
    return Object.entries(statements).map(([id, statement]) => ({
      file,
      line: Number(fieldOf(fieldOf(statement, 'start'), 'line')),
      ran: Number(counts[id]) > 0,
    }));
  });
}

function lcovHits(text: string): Hit[] {
  let file = '';
  const hits: Hit[] = [];
  for (const line of text.split(/\r?\n/u)) {
    if (line.startsWith('SF:')) {
      file = line.slice('SF:'.length).trim();
    } else if (line.startsWith('DA:')) {
      const [number, count] = line.slice('DA:'.length).split(',');
      hits.push({ file, line: Number(number), ran: Number(count) > 0 });
    }
  }
  return hits;
}

function jacocoPackages(report: XmlElement): XmlElement[] {
  const packages: XmlElement[] = [];
  const pending = [report];
  for (const element of pending) {
    appendAll(packages, childrenNamed(element, 'package'));
    appendAll(pending, childrenNamed(element, 'group'));
  }
  return packages;
}

function jacocoHits(text: string): Hit[] {
  const report = parseXml(text);
  if (report.name !== 'report') {
    return [];
  }
  return jacocoPackages(report).flatMap((pkg) =>
    childrenNamed(pkg, 'sourcefile').flatMap((source) => {
      const file = [pkg.attrs['name'], source.attrs['name']].filter(Boolean).join('/');
      return childrenNamed(source, 'line').map((line) => ({
        file,
        line: Number(line.attrs['nr']),
        ran: Number(line.attrs['ci']) > 0,
      }));
    }),
  );
}

function hitsOf(report: string): Hit[] {
  const text = readFileSync(report, 'utf8');
  try {
    if (report.endsWith('.info')) {
      return lcovHits(text);
    }
    return report.endsWith('.xml') ? jacocoHits(text) : istanbulHits(text);
  } catch (error) {
    throw new Error(`${TEST_LAYERS_VARIABLE}: ${report} cannot be read`, { cause: error });
  }
}

type Roots = { readonly projectRoot: string; readonly liveRoot: string };

function acceptsRelativePaths(folder: string, liveRoot: string): boolean {
  return isStrictlyInside(liveRoot, folder) || existsSync(path.join(liveRoot, '.git'));
}

function trackedPathResolver(
  folder: string,
  { projectRoot, liveRoot }: Roots,
  files: readonly string[],
): (reported: string) => string | undefined {
  const roots = [...new Set([liveRoot, realpathSync(liveRoot), projectRoot])];
  const relativeAccepted = acceptsRelativePaths(folder, liveRoot);
  const byName = Map.groupBy(files, (file) => path.posix.basename(file));
  const resolved = new Map<string, string | undefined>();
  function resolve(reported: string): string | undefined {
    const absolute = path.isAbsolute(reported);
    const relative = roots
      .map((root) => normalizeReportPath(reported, root))
      .find((candidate) => candidate !== undefined);
    if (relative === undefined || !(absolute || relativeAccepted)) {
      return undefined;
    }
    const matches = (byName.get(path.posix.basename(relative)) ?? []).filter(
      (file) => file === relative || (!absolute && file.endsWith(`/${relative}`)),
    );
    return matches.length === 1 ? matches[0] : undefined;
  }
  return (reported) => {
    if (!resolved.has(reported)) {
      resolved.set(reported, resolve(reported));
    }
    return resolved.get(reported);
  };
}

function coverageOf(
  hits: readonly Hit[],
  resolve: (reported: string) => string | undefined,
): LayerCoverage {
  const coverage: LayerCoverage = new Map();
  for (const { file: reported, line, ran } of hits) {
    const file = resolve(reported);
    if (file === undefined || !Number.isInteger(line)) {
      continue;
    }
    const lines = coverage.get(file) ?? { measured: new Set(), ran: new Set() };
    coverage.set(file, lines);
    lines.measured.add(line);
    if (ran) {
      lines.ran.add(line);
    }
  }
  return coverage;
}

export function readLayers(
  folder: string,
  roots: Roots,
  files: readonly string[],
): ReadonlyMap<Layer, LayerCoverage> {
  const resolve = trackedPathResolver(folder, roots, files);
  const layers = new Map<Layer, LayerCoverage>();
  for (const layer of LAYERS) {
    const hits = reportFiles(path.join(folder, layer)).flatMap(hitsOf);
    if (hits.length > 0) {
      layers.set(layer, coverageOf(hits, resolve));
    }
  }
  return layers;
}

export function layerReportsDigest(folder: string): string {
  const hash = createHash('sha256');
  for (const layer of LAYERS) {
    for (const report of reportFiles(path.join(folder, layer))) {
      hash.update(`${path.relative(folder, report)}\0`);
      hash.update(readFileSync(report));
    }
  }
  return hash.digest('hex');
}

export function layersFolder(projectRoot: string, value: string | undefined): string | undefined {
  return value === undefined || value === '' ? undefined : path.resolve(projectRoot, value);
}
