import { container } from 'tsyringe';
export const reads = container.register;
export const own = container.isRegistered;