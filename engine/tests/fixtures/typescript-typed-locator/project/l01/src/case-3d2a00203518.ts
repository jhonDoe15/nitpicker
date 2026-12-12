import { Container } from 'inversify';
export const x = (c: Container) => [c.getNamed('a', 'n'), c.getTagged('a', 'k', 'v')];