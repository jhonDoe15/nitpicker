import { Container } from 'inversify';
const c = new Container();
export const x = c.get('a');