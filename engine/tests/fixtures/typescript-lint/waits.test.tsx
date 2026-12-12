import { render, screen, waitFor, waitForElementToBeRemoved, fireEvent } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import * as rtl from '@testing-library/react';

const globalName = /submit/gi;
const plainName = /submit/i;

test('queries with a global flag', () => {
  screen.getByText(/hello/g);
  screen.queryAllByRole('button', { name: /save/g });
  screen.getByRole('button', { name: /save/ });
  screen.findByLabelText(globalName);
  screen.getByTitle(plainName);
  rtl.within(document.body).getAllByText(/a/gm);
});

test('side effects in waitFor', async () => {
  await waitFor(() => {
    fireEvent.click(screen.getByRole('button'));
    expect(screen.getByText('done')).toBeInTheDocument();
  });
  await waitFor(function () {
    userEvent.click(screen.getByRole('button'));
    const view = render(<div />);
  });
  await waitFor(() => fireEvent.keyDown(document.body, { key: 'Enter' }));
  let view;
  await waitFor(() => (view = render(<div />)));
  await waitFor(() => ((view = render(<div />)), 1));
  waitFor(() => {}).then(() => {
    userEvent.click(screen.getByRole('button'));
  });
  await rtl.waitFor(() => {
    const result = fireEvent.click(document.body);
  });
});

test('snapshots in waitFor', async () => {
  await waitFor(() => expect(document.body).toMatchSnapshot());
  await waitForElementToBeRemoved(() => {
    expect(document.body).toMatchInlineSnapshot();
  });
  await rtl.waitFor(() => expect(document.body).toMatchSnapshot());
  expect(document.body).toMatchSnapshot();
});
