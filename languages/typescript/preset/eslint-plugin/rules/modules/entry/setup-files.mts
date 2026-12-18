import path from 'node:path';

const SETUP_STEM = new RegExp(
  String.raw`^(?:setup[-_.]?tests?|tests?[-_.]?setup|setup[-_.]?(?:jest|vitest)|(?:jest|vitest)[-_.]?setup)` +
    String.raw`(?:[-_.][a-z0-9_.-]*)?$`,
  'iu',
);

export function isTestSetupFile(filename: string): boolean {
  const base = path.basename(filename);
  const stem = base.slice(0, base.length - path.extname(base).length);
  return SETUP_STEM.test(stem);
}
