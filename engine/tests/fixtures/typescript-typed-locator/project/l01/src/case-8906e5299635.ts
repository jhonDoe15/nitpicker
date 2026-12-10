import { Container } from '@inversifyjs/container';
export const x = (c: Container) => c.get('a');