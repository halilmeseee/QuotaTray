(() => {
  'use strict';

  const DICT = {
    en: {
      'status.connected': 'Connected',
      'status.stale': 'Stale',
      'age.s': '{n}s ago',
      'age.m': '{n}m ago',
      'age.h': '{n}h ago',
      'unit.tokens': 'tokens',
      'unit.requests': 'requests',
      'state.notInstalled': 'Not installed',
      'state.noUsage': 'No usage yet',
      'footer.autoRefresh': 'Auto-refresh',
      'footer.intervalTitle': 'Cycle refresh interval (15s / 30s)',
      'footer.showTokens': 'Show tokens',
      'meta.session': 'Spent {used} · Left {left}',
      'meta.general': '7d total {total}',
      'meta.details': 'in {in} · out {out} · cache {cache}',
      'btn.refresh': 'Refresh',
      'btn.minimize': 'Minimize',
      'btn.hide': 'Hide to tray',
      'btn.lang': 'Dil / Language',
      'theme.label': 'Theme: {mode}',
      'theme.system': 'System',
      'theme.dark': 'Dark',
      'theme.light': 'Light',
      'menu.exit': 'Exit',
    },
    tr: {
      'status.connected': 'Bağlı',
      'status.stale': 'Güncel değil',
      'age.s': '{n} sn önce',
      'age.m': '{n} dk önce',
      'age.h': '{n} sa önce',
      'unit.tokens': 'token',
      'unit.requests': 'istek',
      'state.notInstalled': 'Kurulu değil',
      'state.noUsage': 'Henüz kullanım yok',
      'footer.autoRefresh': 'Otomatik yenile',
      'footer.intervalTitle': 'Yenileme aralığını değiştir (15s / 30s)',
      'footer.showTokens': 'Tokenleri göster',
      'meta.session': 'Harcanan: {used} · Kalan: {left}',
      'meta.general': '7 gün toplam: {total}',
      'meta.details': 'giriş {in} · çıkış {out} · önbellek {cache}',
      'btn.refresh': 'Yenile',
      'btn.minimize': 'Simge durumuna küçült',
      'btn.hide': 'Tepsiye gizle',
      'btn.lang': 'Dil / Language',
      'theme.label': 'Tema: {mode}',
      'theme.system': 'Sistem',
      'theme.dark': 'Koyu',
      'theme.light': 'Açık',
      'menu.exit': 'Çıkış',
    },
  };

  function resolveLang(settings) {
    const raw = typeof settings === 'string' ? settings : (settings && settings.lang);
    if (raw === 'tr' || raw === 'en') return raw;
    const nav = (typeof navigator !== 'undefined' && (navigator.language || (navigator.languages && navigator.languages[0]))) || '';
    return String(nav).toLowerCase().startsWith('tr') ? 'tr' : 'en';
  }

  let currentLang = resolveLang('auto');

  function setLang(settingsOrLang) {
    currentLang = resolveLang(settingsOrLang);
    if (typeof document !== 'undefined' && document.documentElement) {
      document.documentElement.lang = currentLang;
    }
    return currentLang;
  }

  function getLang() {
    return currentLang;
  }

  function t(key, params) {
    const table = DICT[currentLang] || DICT.en;
    let text = Object.prototype.hasOwnProperty.call(table, key)
      ? table[key]
      : (Object.prototype.hasOwnProperty.call(DICT.en, key) ? DICT.en[key] : key);
    if (params) {
      for (const k of Object.keys(params)) {
        text = text.replace(new RegExp(`\\{${k}\\}`, 'g'), String(params[k]));
      }
    }
    return text;
  }

  window.resolveLang = resolveLang;
  window.setLang = setLang;
  window.getLang = getLang;
  window.t = t;
})();
