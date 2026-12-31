import { statSync } from 'node:fs';
import path from 'node:path';
import { readCpdXml, type CpdXml } from './cpd-xml.mts';

type Parsed = { readonly stamp: string; readonly report: CpdXml };

const parsedReports = new Map<string, Parsed>();

function stampOf(file: string): string {
  const { size, mtimeNs, ctimeNs, ino } = statSync(file, { bigint: true });
  return [size, mtimeNs, ctimeNs, ino].join(':');
}

export function parsedCpdReport(
  { reportRoot, xml }: { readonly reportRoot: string; readonly xml: string },
  projectRoot: string,
  nameOf: (reported: string) => string,
): CpdXml {
  const key = [projectRoot, reportRoot].join('\0');
  const stamp = stampOf(path.join(reportRoot, 'cpd.xml'));
  const known = parsedReports.get(key);
  if (known?.stamp === stamp) {
    return known.report;
  }
  const report = readCpdXml(xml, nameOf);
  parsedReports.set(key, { stamp, report });
  return report;
}
