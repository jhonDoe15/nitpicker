import { use } from 'react';
import { loadUser } from './annotation';
export function C() {
  use(loadUser());
  return null;
}
