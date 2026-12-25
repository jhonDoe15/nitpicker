import { compile } from 'handlebars';
export const show = (data: object) => compile('<p>{{a}}</p>')(data);
