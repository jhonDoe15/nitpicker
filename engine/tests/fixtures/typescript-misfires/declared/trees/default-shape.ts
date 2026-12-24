import type { Shape } from './shapes';
export default interface Leaf {
  children: Leaf[];
  shape: Shape;
}
