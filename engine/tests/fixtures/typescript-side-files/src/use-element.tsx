import { use } from 'react';
import { loadUser } from './element';
export function C() {
  use(loadUser());
  return null;
}
