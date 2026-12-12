import { Container } from 'inversify';
export const provider = { provide: 'a', useFactory(c: Container) { return c.get('b'); } };