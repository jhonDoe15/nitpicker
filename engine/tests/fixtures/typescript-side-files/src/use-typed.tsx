import { use } from 'react';
import { loadUser } from './typed';
export function C() {
  use(loadUser());
  return null;
}
