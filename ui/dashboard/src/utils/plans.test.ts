import { formatLimit, hasRoom, isEnabled, upgradeMessage } from './plans';

describe('plan helpers', () => {
  it('reads flags and limits, treating missing keys as not included', () => {
    expect(isEnabled({ conversions: true }, 'conversions')).toBe(true);
    expect(isEnabled({ conversions: false }, 'conversions')).toBe(false);
    expect(isEnabled({}, 'conversions')).toBe(false);
    expect(isEnabled(undefined, 'conversions')).toBe(false);
    expect(isEnabled({ custom_domains: null }, 'custom_domains')).toBe(true);
    expect(isEnabled({ custom_domains: 0 }, 'custom_domains')).toBe(false);
  });

  it('knows whether one more fits', () => {
    expect(hasRoom({ custom_domains: 3 }, 'custom_domains', 2)).toBe(true);
    expect(hasRoom({ custom_domains: 3 }, 'custom_domains', 3)).toBe(false);
    expect(hasRoom({ custom_domains: null }, 'custom_domains', 1000)).toBe(true);
    expect(hasRoom({}, 'custom_domains', 0)).toBe(false);
  });

  it('formats limits and upgrade hints', () => {
    expect(formatLimit(null)).toBe('Unlimited');
    expect(formatLimit(3)).toBe('3');
    expect(formatLimit(false)).toBe('Not included');
    expect(upgradeMessage({ key: 'conversions', value: false })).toBe(
      'Conversion tracking is not included in your plan. Upgrade your plan to use it.'
    );
  });
});
