import { createHash } from 'node:crypto'; function fingerprint(value) { return createHash('md5').update(value).digest('hex'); }
