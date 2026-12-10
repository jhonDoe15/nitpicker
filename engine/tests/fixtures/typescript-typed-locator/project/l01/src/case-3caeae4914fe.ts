import { container } from 'tsyringe';
export const x = container.createChildContainer().resolve('a');