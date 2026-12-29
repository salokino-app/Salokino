import React from 'react';
import { render, screen } from '@testing-library/react-native';
import App from '../src/App';

test('shows the remote control placeholder', async () => {
  await render(<App />);
  expect(screen.getByText('Salokino Remote')).toBeOnTheScreen();
});

test('keeps the title readable at the system text size', async () => {
  await render(<App />);
  const title = screen.getByRole('header');
  expect(title.props.allowFontScaling).not.toBe(false);
  expect(title.props.numberOfLines).toBeUndefined();
});
