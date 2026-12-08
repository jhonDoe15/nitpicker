import pino from 'pino';
const log = pino();
log.fatal(new Error('x'), 'failed', detail);