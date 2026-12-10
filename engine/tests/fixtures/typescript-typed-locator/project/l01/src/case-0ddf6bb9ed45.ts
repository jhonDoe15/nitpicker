import { Container } from 'typedi';
export const x = Container.of('tenant').get('a');