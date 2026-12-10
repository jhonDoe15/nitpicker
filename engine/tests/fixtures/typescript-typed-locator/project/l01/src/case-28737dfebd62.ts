import { container } from 'tsyringe';
export const all = ['a'].map(container.resolve);