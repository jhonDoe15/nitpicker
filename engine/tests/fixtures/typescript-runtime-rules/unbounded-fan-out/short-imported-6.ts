import { keys } from './short-regions';
await Promise.all(keys.map((region) => fetch(region)));
