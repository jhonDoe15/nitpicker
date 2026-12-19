import type { SarifLog, SarifResult } from '../../../jpa/jpa-types.mts';
import { byText } from '../../../../../../shared/text-order/by-text.mts';
import type { SourceReader } from '../../../typed/java-values.mts';
import { fingerprintsOf } from './init-cycles.mts';

const RULE = 'GenericPackageName';
const COMMENTS = /\/\*[\s\S]*?\*\/|\/\/[^\n]*/gu;
const DECLARATION = /(?:^|[\s)])package\s([^;]*);/u;
const WHITESPACE = /\s/gu;
const NAME = /^[\p{L}\p{N}_$.]+$/u;
const MODULE_FOLDER = /^(?:(.*?)\/)?src\//u;
const LISTED_FILES = 5;

type Site = { readonly result: SarifResult; readonly uri: string; readonly name: string };

function uriOf(result: SarifResult): string | undefined {
  return result.locations?.[0]?.physicalLocation?.artifactLocation?.uri;
}

function declaredPackage(text: string | undefined): string | undefined {
  const declared =
    text === undefined
      ? undefined
      : DECLARATION.exec(text.replaceAll(COMMENTS, ' '))?.[1]?.replaceAll(WHITESPACE, '');
  return declared !== undefined && NAME.test(declared) ? declared : undefined;
}

function siteOf(result: SarifResult, sourceText: SourceReader): Site | undefined {
  const uri = uriOf(result);
  const text = result.ruleId === RULE && uri !== undefined ? sourceText(uri) : undefined;
  const name = declaredPackage(text);
  return uri === undefined || name === undefined ? undefined : { result, uri, name };
}

function sourceRootOf(uri: string, name: string): string {
  const folder = uri.includes('/') ? uri.slice(0, uri.lastIndexOf('/')) : '';
  const packagePath = name.replaceAll('.', '/');
  return folder.endsWith(packagePath)
    ? folder.slice(0, folder.length - packagePath.length)
    : folder;
}

function moduleOf(uri: string, name: string): string {
  const match = MODULE_FOLDER.exec(uri);
  return match === null ? sourceRootOf(uri, name) : (match[1] ?? '');
}

function keyOf({ uri, name }: Site): string {
  return `${moduleOf(uri, name)}:${name}`;
}

function listing(sites: readonly Site[]): string {
  const shown = sites.slice(0, LISTED_FILES).map(({ uri }) => uri);
  const more = sites.length - shown.length;
  return more > 0 ? `${shown.join(', ')} and ${String(more)} more` : shown.join(', ');
}

function merged(first: Site, others: readonly Site[]): SarifResult {
  const plural = others.length === 1 ? '' : 's';
  const text = `${first.result.message?.text ?? ''} The package ${first.name} is declared in ${String(others.length)} other file${plural}: ${listing(others)}.`;
  const place =
    others.length === 0
      ? first.result
      : { ...first.result, message: { ...first.result.message, text } };
  return {
    ...place,
    partialFingerprints: { ...fingerprintsOf(first.result), 'nitpicker/subject': keyOf(first) },
  };
}

function addTo(groups: Map<string, Site[]>, site: Site | undefined): void {
  if (site === undefined) {
    return;
  }
  const group = groups.get(keyOf(site));
  if (group) {
    group.push(site);
  } else {
    groups.set(keyOf(site), [site]);
  }
}

function grouped(results: readonly SarifResult[], sourceText: SourceReader): SarifResult[] {
  const sites = results.map((result) => siteOf(result, sourceText));
  const groups = new Map<string, Site[]>();
  for (const site of sites) {
    addTo(groups, site);
  }
  const sorted = new Map(
    [...groups].map(([key, members]) => [key, members.toSorted((a, b) => byText(a.uri, b.uri))]),
  );
  return results.flatMap((result, at) => {
    const site = sites[at];
    const members = site === undefined ? undefined : sorted.get(keyOf(site));
    if (site === undefined || members === undefined) {
      return [result];
    }
    return members[0] === site ? [merged(site, members.slice(1))] : [];
  });
}

export function withGenericPackagesOnce(log: SarifLog, sourceText: SourceReader): SarifLog {
  return {
    ...log,
    runs: (log.runs ?? []).map((run) => ({
      ...run,
      results: grouped(run.results ?? [], sourceText),
    })),
  };
}
