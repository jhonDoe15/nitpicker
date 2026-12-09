import { use } from 'react';
import { loadUser } from './clean';
export function C() {
  use(loadUser());
  return null;
}
