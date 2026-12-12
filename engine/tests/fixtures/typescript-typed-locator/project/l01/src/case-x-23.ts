import { container } from 'tsyringe';
function local(token: string) { return container.resolve(token); }
const alias = local;
export const x = [local('a'), alias('b'), [1].map(() => local('c'))];
export default local;
