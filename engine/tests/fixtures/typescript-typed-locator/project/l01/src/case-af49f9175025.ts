import { Container, Service } from 'typedi';
export const wire = () => Container.set({ id: 'a', factory: () => Container.get('b') });
@Service({ factory: () => Container.get('c') })
export class Orders {}