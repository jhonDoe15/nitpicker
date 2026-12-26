import { fieldOf, fieldsOf, parseJson, textOf } from '../../../../../shared/values/readers.mts';
import type { Manifest, TypesReport } from './report-types.mts';

export function readManifest(text: string): Manifest {
  const manifest = parseJson(text);
  if (typeof fieldOf(manifest, 'formatter') !== 'string') {
    throw new Error('The manifest report is malformed');
  }
  return { ...fieldsOf(manifest), formatter: textOf(fieldOf(manifest, 'formatter')) };
}

export function readTypesReport(text: string): TypesReport {
  const report = parseJson(text);
  return { checker: textOf(fieldOf(report, 'checker')), output: textOf(fieldOf(report, 'output')) };
}
