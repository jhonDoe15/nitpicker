import axios from 'axios';
import { createServer } from 'node:http';
import { Redis } from 'ioredis';

export const cache = new Redis();
export const users = new UserService(cache);
export const http = axios.create({ baseURL: 'https://example.test' });
export const server = createServer();
export const pool = new pg.Pool();
export const request = new SendEmailCommand({});
export const failure = new Error('plain value');
export const map = new Map<string, number>();
export const remote = new sdk.clients['S3Client']();
export const field = new this.#Client();
export const made = factory.createClient();
export const ws = new WebSocket('wss://example.test');
export const notified = new (class Emitter {})();
