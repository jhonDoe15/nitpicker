import pino from 'pino';
const log = pino();
log.trace({ id }, 'retry ' + attempt);