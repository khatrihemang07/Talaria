/** A device may remember where it was from an earlier version: every such view must still open. */
import { describe, expect, it } from 'vitest';
import { jumpOf, listInput, viewOf } from './view';

describe('a remembered view', () => {
  it.each([
    ['overview', 'analysis'],
    ['monthly', 'analysis'],
    ['balances', 'accounts'],
    ['accounts', 'accounts'],
    ['transactions', 'transactions'],
    ['something else', 'analysis'],
  ])('opens %s at %s, and Back leads the same way', (place, now) => {
    expect(viewOf({ place }).place).toBe(now);
    expect(viewOf({ place: 'transactions', from: place }).from).toBe(
      now === 'transactions' ? undefined : now,
    );
  });

  it('starts on Analysis where nothing is remembered', () => {
    expect(viewOf(undefined).place).toBe('analysis');
    expect(viewOf({}).place).toBe('analysis');
  });

  it('has no Back from Every month to the Analysis it has become', () => {
    expect(viewOf({ place: 'monthly', from: 'overview' }).from).toBeUndefined();
  });

  it('drops the financial year, and its days with it', () => {
    const view = viewOf({ period: 'year', span: { from: '2026-04-01', to: '2026-11-30' } });
    expect(view.period).toBeUndefined();
    expect(view.span).toBeUndefined();
  });

  it('keeps a kind that is still offered, with the days an arrow went to', () => {
    const span = { from: '2025-12-01', to: '2026-05-31' };
    expect(viewOf({ period: 'six', span })).toMatchObject({ period: 'six', span });
  });

  it('ignores the month the list was of before', () => {
    const view = viewOf({ place: 'transactions', tmonth: '2026-09' });
    expect(listInput(view)).toEqual({});
    expect(jumpOf(view)).toBeUndefined();
  });

  it.each([
    [{ period: 'custom' }],
    [{ period: 'custom', span: { from: '2026-02-30', to: '2026-03-31' } }],
    [{ period: 'custom', span: { from: '2026-05-01', to: '2026-04-30' } }],
    [{ period: 'custom', span: { from: '2000-01-01', to: '2026-01-01' } }],
  ])('forgets days of one’s own that would be refused: %o', (state) => {
    const view = viewOf(state);
    expect(view.period).toBeUndefined();
    expect(view.span).toBeUndefined();
  });

  it('forgets the same of an account’s page', () => {
    const view = viewOf({ aperiod: 'custom', aspan: { from: 'x', to: 'y' } });
    expect(view.aperiod).toBeUndefined();
    expect(view.aspan).toBeUndefined();
  });

  it.each(['nonsense', '2026-02-30', '1999-12-31', '2101-01-01'])('forgets the day %s', (day) => {
    expect(viewOf({ place: 'balances', day }).day).toBeUndefined();
    expect(viewOf({ tfrom: day }).tfrom).toBeUndefined();
    expect(viewOf({ tto: day }).tto).toBeUndefined();
  });

  it('forgets days that cross, and a month that is none', () => {
    const view = viewOf({ tfrom: '2026-05-02', tto: '2026-05-01', at: '2026-13' });
    expect(view.tfrom).toBeUndefined();
    expect(view.tto).toBeUndefined();
    expect(view.at).toBeUndefined();
  });
});

describe('what is asked of the list', () => {
  it('jumps to a month by asking for what is before the next one', () => {
    expect(jumpOf(viewOf({ at: '2026-12' }))).toBe('2027-01-01');
    expect(jumpOf(viewOf({ at: '2026-02' }))).toBe('2026-03-01');
  });

  it('is of the account whose page is open, whatever was filtered by', () => {
    const view = viewOf({ place: 'accounts', open: 'gharbour', account: 'abank' });
    expect(listInput(view)).toEqual({ account: 'gharbour' });
  });
});
