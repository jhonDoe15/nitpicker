import { createContainer } from 'awilix';
const c = createContainer();
export const x = (c.cradle as unknown as () => void)();