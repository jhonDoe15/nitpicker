import { FILE_NAME_CONVENTION } from './file-name-casing.mts';
import { ASSERTION_HELPERS_CONVENTION } from './measures/assertion-functions.mts';
import { DATA_CONVENTIONS } from './measures/data-conventions.mts';
import { DETACHED_WORK_RUNNERS_CONVENTION } from './measures/detached-work-runners.mts';
import { JSX_CONVENTIONS } from './measures/jsx-conventions.mts';
import { SOFT_DELETE_FILTERS_CONVENTION } from './measures/database/soft-delete-filters.mts';
import { TRANSACTIONS_CONVENTION } from './measures/database/transactions.mts';
import { ROUTE_AUTH_CONVENTION } from './measures/routes/route-auth.mts';
import { PRETTIER_CONVENTIONS } from './prettier-conventions.mts';
import { TYPE_IMPORT_CONVENTION } from './type-import-style.mts';
import { BLANK_LINES_CONVENTION } from './measures/spacing/blank-lines.mts';

const SHARED_CONVENTIONS = [
  ...PRETTIER_CONVENTIONS,
  ...DATA_CONVENTIONS,
  FILE_NAME_CONVENTION,
  ASSERTION_HELPERS_CONVENTION,
  DETACHED_WORK_RUNNERS_CONVENTION,
  TRANSACTIONS_CONVENTION,
  SOFT_DELETE_FILTERS_CONVENTION,
  ROUTE_AUTH_CONVENTION,
  BLANK_LINES_CONVENTION,
];

export const JAVASCRIPT_CONVENTIONS = SHARED_CONVENTIONS;
export const TYPESCRIPT_CONVENTIONS = [
  ...SHARED_CONVENTIONS,
  ...JSX_CONVENTIONS,
  TYPE_IMPORT_CONVENTION,
];
