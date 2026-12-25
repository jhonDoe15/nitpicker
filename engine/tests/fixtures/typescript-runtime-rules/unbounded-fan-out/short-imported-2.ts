import { BY_NAME } from './short-regions';
await Promise.all(Object.values(BY_NAME).map((region) => fetch(region)));
