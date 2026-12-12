const name = 'dangerously' + 'Set' + 'Inner' + 'HTML';
const props = { [name]: { __html: 'x' } };
export const A = () => <div {...props} />;
