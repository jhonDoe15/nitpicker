import template from 'lodash/template';
export const show = (data: object) => template('a')(data);
