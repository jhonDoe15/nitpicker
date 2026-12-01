import { render } from '../missing/own-render';

test('queries from the project render helper', () => {
  const { getByText } = render(<p />);
  getByText('page');
});
