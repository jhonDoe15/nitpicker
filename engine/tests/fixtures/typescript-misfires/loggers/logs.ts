import winston from 'winston';
import { format, level } from './formats';

const quoted = winston.createLogger({ 'format': format });
quoted.info('loaded %s', 'x');

const computed = winston.createLogger({ ['format']: format });
computed.info('loaded %s', 'x');

const known = winston.createLogger({ 'format': winston.format.json() });
known.info('loaded %s', 'x');

const other = winston.createLogger({ 'level': level });
other.info('loaded %s', 'x');
