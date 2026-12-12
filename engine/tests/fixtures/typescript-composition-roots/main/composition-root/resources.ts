import { Redis } from 'ioredis';

export const cache = new Redis();
export const users = new UserService(cache);
