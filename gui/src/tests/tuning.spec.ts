import { describe, it, expect } from 'vitest';
import { draftOf, keys, limits, parseDraft } from '@/features/settings/tuning';

describe('advanced transfer settings', () => {
  it('round trips CLI defaults and exact units', () => {
    const draft = draftOf();
    expect(parseDraft(draft).errors).toEqual({});
    expect(parseDraft({...draft, chunk: '512KiB', window: '9MiB', udpBuffer: '1048577', keepaliveSecs: '0'}).patch)
      .toMatchObject({chunk: 524288, window: 9437184, udpBuffer: 1048577, keepaliveSecs: 0});
  });
  it.each(keys)('checks both limits for %s', key => {
    const [min,max] = limits[key];
    const check = (n:number) => parseDraft({...draftOf(), keepaliveSecs:'0', idleTimeoutSecs:'300', [key]:String(n)}).errors[key];
    expect(check(min)).toBeUndefined();
    expect(check(max)).toBeUndefined();
    expect(check(min - 1)).toBe('range');
    expect(check(max + 1)).toBe('range');
  });
  it('rejects fractional sizes, illegal units, and conflicting timeouts', () => {
    const parsed = parseDraft({...draftOf(),chunk:'1.5MiB',window:'10MB',mtu:'1200KiB',idleTimeoutSecs:'10'});
    expect(parsed.errors).toEqual({chunk:'range',window:'range',mtu:'range',idleTimeoutSecs:'timeout'});
  });
});
