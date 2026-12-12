import { Container } from 'inversify';
import { Container as Inner } from '@inversifyjs/container';
export const x = (c: Container, d: Inner) => [c.get('a'), d.get('b')];
