import { elements } from './store';
export const ids = elements.filter((e) => !e.isDeleted).map((e) => e.id);