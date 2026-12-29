import React from 'react';
import { fireEvent, render, screen } from '@testing-library/react-native';
import App from '../src/App';

jest.mock('../src/discovery/nsd', () => ({ discover: () => () => {} }));

test('shows the name of the remote', async () => {
  await render(<App />);
  expect(screen.getByText('Salokino Remote')).toBeOnTheScreen();
});

test('keeps the title readable at the system text size', async () => {
  await render(<App />);
  const title = screen.getByText('Salokino Remote');
  expect(title.props.allowFontScaling).not.toBe(false);
  expect(title.props.numberOfLines).toBeUndefined();
});

test('shows and hides the about text', async () => {
  await render(<App />);
  expect(screen.queryByTestId('about-text')).not.toBeOnTheScreen();

  await fireEvent.press(screen.getByRole('button', { name: 'About' }));
  expect(screen.getByTestId('about-text')).toBeOnTheScreen();

  await fireEvent.press(screen.getByRole('button', { name: 'Hide about' }));
  expect(screen.queryByTestId('about-text')).not.toBeOnTheScreen();
});
