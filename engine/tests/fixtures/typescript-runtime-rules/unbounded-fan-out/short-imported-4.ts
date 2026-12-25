import { found } from './short-regions';
await Promise.all(found.map((region) => fetch(region)));
