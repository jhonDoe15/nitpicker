import bunyan from 'bunyan';
const log = bunyan.createLogger({ name: 'app' });
log.trace({ id }, 'retry ' + attempt);