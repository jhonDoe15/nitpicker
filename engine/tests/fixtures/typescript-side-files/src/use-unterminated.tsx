import { use } from 'react';
import { loadUser } from './unterminated';
export function C() {
  use(loadUser());
  return null;
}
