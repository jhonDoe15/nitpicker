import { use } from 'react';
import { loadUser } from './broken-value';
export function C() {
  use(loadUser());
  return null;
}
