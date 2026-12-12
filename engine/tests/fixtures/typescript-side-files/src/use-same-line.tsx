import { use } from 'react';
import { loadUser } from './same-line';
export function C() {
  use(loadUser());
  return null;
}
