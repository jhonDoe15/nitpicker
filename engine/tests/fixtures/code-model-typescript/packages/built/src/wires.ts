import { open } from '../../shop/src/internal/io';

export const wire = (path: string) => open(path);
