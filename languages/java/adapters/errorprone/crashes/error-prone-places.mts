import { normalizeReportPath } from '../../../../../shared/ingest/report-records.mts';

export type Finding = Readonly<Record<string, unknown>>;

export function toolError(rule: string, message: string): Finding {
  return {
    tool: 'errorprone',
    rule,
    path: '.',
    identity: rule,
    message,
    classification: 'tool-error',
  };
}

function relativeTo(file: string, root: string): string | undefined {
  const normalized: unknown = normalizeReportPath(file, root);
  return typeof normalized === 'string' ? normalized : caseInsensitiveRelative(file, root);
}

export function projectRelative(file: string, roots: readonly string[]): string[] {
  return roots.map((root) => relativeTo(file, root)).filter((relative) => relative !== undefined);
}

function slashed(text: string): string {
  return text.replaceAll('\\', '/');
}

function caseInsensitiveRelative(file: string, root: string): string | undefined {
  if (process.platform !== 'win32') {
    return undefined;
  }
  const prefix = `${slashed(root).replace(/\/+$/u, '')}/`;
  const candidate = slashed(file);
  if (!candidate.toLowerCase().startsWith(prefix.toLowerCase())) {
    return undefined;
  }
  const normalized: unknown = normalizeReportPath(candidate.slice(prefix.length));
  return typeof normalized === 'string' ? normalized : undefined;
}
