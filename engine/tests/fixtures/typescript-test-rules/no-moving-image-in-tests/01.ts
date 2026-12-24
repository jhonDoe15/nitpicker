import { GenericContainer } from 'testcontainers';
import { PostgreSqlContainer } from '@testcontainers/postgresql';

const CACHE = 'redis:latest';
const PINNED = 'redis:7.4';

export const untagged = new GenericContainer('nginx');
export const database = new PostgreSqlContainer('postgres:latest');
export const cache = new GenericContainer(CACHE);
export const template = new GenericContainer(`mongo`);

export class QueueContainer extends GenericContainer {
  constructor() {
    super('rabbitmq');
  }
}

const BASE = 'memcached' as const;
const COPY = BASE;
export const copied = new GenericContainer(COPY!);
