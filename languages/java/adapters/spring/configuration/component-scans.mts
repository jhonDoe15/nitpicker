import { lineAt } from '../../../../../shared/conventions/lines.mts';
import { javaOutline } from '../../../source/frames/java-members.mts';
import { typeHeader } from '../../reporting/startup-state/java-type-names.mts';
import { blankComments, blankLiterals, packageOf } from '../../review-rules/java-sources.mts';
import type { JavaFinding } from '../../typed/java-values.mts';

const AUTO = /@(?:org\.springframework\.boot\.autoconfigure\.)?AutoConfiguration\b/u;
const APPLICATION = /@(?:[\w.]+\.)?SpringBootApplication\b/u;
const SCAN = /@(?:org\.springframework\.context\.annotation\.)?ComponentScan\b/gu;

function localPackages(tail: string, pkg: string): boolean {
  const args = tail.trimStart();
  if (!args.startsWith('(')) return true;
  const values = /^\(\s*(?:(?:value|basePackages)\s*=\s*)?([^()]*)\)/u.exec(args)?.[1]?.trim();
  if (values === undefined) return false;
  const list = values
    .replace(/^\{([\s\S]*)\}$/u, '$1')
    .trim()
    .replace(/,$/u, '');
  return (
    list === '' ||
    list.split(',').every((item) => {
      const name = /^"([\w$.]+)"$/u.exec(item.trim())?.[1];
      return name === pkg || name?.startsWith(`${pkg}.`);
    })
  );
}

function localScan(source: string, line: number): boolean {
  const clean = blankLiterals(source);
  const pkg = packageOf(clean);
  if (!pkg) return false;
  const text = blankComments(source);
  return javaOutline(clean).some((type) => {
    const header = typeHeader(clean, type);
    if (!AUTO.test(header) || APPLICATION.test(header)) return false;
    const start = Number(type.start) - header.length;
    const scans = [...header.matchAll(SCAN)];
    return (
      scans.some((scan) => lineAt(clean, start + scan.index) === line) &&
      scans.every((scan) =>
        localPackages(text.slice(start + scan.index + scan[0].length, type.start), pkg),
      )
    );
  });
}

export function withoutLocalAutoScans(
  findings: readonly JavaFinding[],
  read: (file: string) => string | undefined,
): JavaFinding[] {
  return findings.filter(
    ({ rule, path, location }) =>
      rule !== 'SpringNoComponentScan' ||
      location?.line === undefined ||
      !localScan(read(path) ?? '', location.line),
  );
}
