import { valueOr } from '../../values/attempt/attempt.mts';
import { normalizeReportPath } from '../paths/report-path.mts';

export function decodeOrKeepRawUri(uri: string): string {
  return valueOr(() => decodeURIComponent(uri), uri);
}

export function normalizeUri(uri: string, root?: string): string | undefined {
  let candidate = decodeOrKeepRawUri(uri)
    .replace(/^file:\/\//, '')
    .replaceAll('\\', '/');
  if (/^\/[A-Za-z]:\//.test(candidate)) {
    candidate = candidate.slice(1);
  }
  return normalizeReportPath(candidate, root);
}
