import { createHash } from 'node:crypto'; function cacheKey(url) { return createHash('md5').update(url).digest('hex'); }
