import { describe, expect, it } from 'vitest';
import { ApiRequestError } from '../api';
import { BACKEND_ERROR_CODES, MESSAGES, dirForLang, formatApiError } from '../i18n';

describe('i18n dictionary & BiDi contract', () => {
  it('maintains strict non-empty key parity between fa and en translations', () => {
    const faKeys = Object.keys(MESSAGES.fa).sort();
    const enKeys = Object.keys(MESSAGES.en).sort();
    expect(faKeys).toEqual(enKeys);

    for (const key of faKeys) {
      const faVal = MESSAGES.fa[key as keyof typeof MESSAGES.fa];
      const enVal = MESSAGES.en[key as keyof typeof MESSAGES.en];
      if (typeof faVal === 'string' && typeof enVal === 'string') {
        expect(faVal.trim().length, `fa.${key} must be non-empty`).toBeGreaterThan(0);
        expect(enVal.trim().length, `en.${key} must be non-empty`).toBeGreaterThan(0);
      }
    }
  });

  it('maps lang codes to exact RTL/LTR document direction', () => {
    expect(dirForLang('fa')).toBe('rtl');
    expect(dirForLang('en')).toBe('ltr');
  });

  it('localizes every backend and client error code in both fa and en', () => {
    for (const code of [...BACKEND_ERROR_CODES, 'network_error', 'http_error', 'unknown_code']) {
      const err = new ApiRequestError(400, code, 'raw detail');
      const faMsg = formatApiError('fa', err);
      const enMsg = formatApiError('en', err);
      expect(faMsg.length).toBeGreaterThan(0);
      expect(enMsg.length).toBeGreaterThan(0);
      expect(faMsg).not.toBe(enMsg);
    }
  });
});
