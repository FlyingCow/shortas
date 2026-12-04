import React from 'react';
import { render, screen } from '@testing-library/react';
import App from './App';

test('renders the Shortas hero heading', () => {
  render(<App />);
  const heading = screen.getByRole('heading', { level: 1 });
  expect(heading).toHaveTextContent(/built for speed/i);
});

test('renders the pricing section after How It Works and before Stats', () => {
  const { container } = render(<App />);
  const sections = Array.from(container.querySelectorAll('section'));
  const pricing = sections.findIndex((s) => s.id === 'pricing');
  expect(pricing).toBeGreaterThan(0);
  expect(sections[pricing - 1].id).toBe('how-it-works');
  expect(sections[pricing + 1]).toHaveClass('stats');
});
