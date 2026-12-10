import { createContainer } from 'awilix';
const c = createContainer();
export const { cradle } = c;
export const { cradle: { mailer } } = c;
let cradle2; ({ cradle: cradle2 } = c);
export const y = cradle2;
