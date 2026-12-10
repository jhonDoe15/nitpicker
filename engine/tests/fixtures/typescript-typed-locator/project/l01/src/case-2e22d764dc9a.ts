import { container } from 'tsyringe';
export const x = container.resolve.bind(container)('a');