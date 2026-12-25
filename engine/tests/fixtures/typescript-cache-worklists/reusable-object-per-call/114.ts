import _ from 'lodash';
export const greet = (name: string) => _.template('Hello <%= name %>')({ name });
