import bunyan from 'bunyan';
const log = bunyan.createLogger({ name: 'app' });
log.warn('retry ' + attempt);