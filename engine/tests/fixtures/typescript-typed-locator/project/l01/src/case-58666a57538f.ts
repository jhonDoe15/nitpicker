import { Container } from 'inversify';
export const x = (c: Container) => c.getAsync('a');