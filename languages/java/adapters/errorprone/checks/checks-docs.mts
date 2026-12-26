import { readFileSync } from 'node:fs';
import path from 'node:path';
import { CHECKS_FILE, type ErrorProneChecks, checksOf } from './checks-shape.mts';

const PACKAGE_ROOT = path.resolve(import.meta.dirname, '../../../../..');

export function errorProneChecks(): ErrorProneChecks {
  return checksOf(JSON.parse(readFileSync(path.join(PACKAGE_ROOT, CHECKS_FILE), 'utf8')));
}
