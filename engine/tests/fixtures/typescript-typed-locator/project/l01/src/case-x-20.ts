import { Container } from '@inversifyjs/container';
import { third } from './shared/extra';
export const x = (c: Container) => [c.get('a'), third('b')];
