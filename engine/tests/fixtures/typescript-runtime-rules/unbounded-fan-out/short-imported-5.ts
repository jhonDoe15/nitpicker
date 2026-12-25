import { grown } from './short-regions';
await Promise.all(grown.map((region) => fetch(region)));
