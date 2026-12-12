import { Container } from 'typedi';
const options = (make: () => unknown) => ({ factory: make });
export const plainFactory = { factory: () => Container.get('b') };
export const wrapped = options(() => Container.get('c'));