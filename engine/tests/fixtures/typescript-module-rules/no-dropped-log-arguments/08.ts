import pino from 'pino';
const log = pino();
log.warn({ id }, 'loaded', config, other);