(() => {
  'use strict';

  const RING_RADIUS = 47;
  const RING_CIRCUMFERENCE = 2 * Math.PI * RING_RADIUS;
  const TOOL_ORDER = ['claude', 'gemini', 'codex'];
  const THEME_CYCLE = ['system', 'dark', 'light'];
  const ALLOWED_URLS = {
    github: 'https://github.com/halilmeseee/QuotaTray',
    site: 'https://halilmeseee.dev',
  };

  const hasTauri = Boolean(window.__TAURI__ && window.__TAURI__.core && window.__TAURI__.event);
  const tauriInvoke = hasTauri ? window.__TAURI__.core.invoke : null;
  const tauriListen = hasTauri ? window.__TAURI__.event.listen : null;

  // Browser preview mock (used only when window.__TAURI__ is undefined)
  let mockSettings = {
    theme: 'dark',
    lang: 'auto',
    auto_refresh: true,
    refresh_secs: 30,
    show_tokens: false,
  };

  function createMockSnapshot() {
    return {
      updated_at: Date.now() - 14000,
      tools: [
        {
          id: 'claude',
          name: 'Claude Code',
          installed: true,
          has_data: true,
          unit: 'tokens',
          percent: 68,
          session: { used: 142400, limit: 500000, remaining: 357600 },
          general: { used: 1200000 },
          details: { input: 1200, output: 3400, cache_read: 92000, cache_create: 6000 },
        },
        {
          id: 'gemini',
          name: 'Gemini CLI',
          installed: true,
          has_data: true,
          unit: 'requests',
          percent: 34,
          session: { used: 170, limit: 500, remaining: 330 },
          general: { used: 215 },
          details: null,
        },
        {
          id: 'codex',
          name: 'Codex CLI',
          installed: true,
          has_data: true,
          unit: 'tokens',
          percent: 21,
          session: { used: 42000, limit: 200000, remaining: 158000 },
          general: { used: 318000 },
          details: { input: 18500, output: 9100, cache_read: 14400, cache_create: 0 },
        },
      ],
    };
  }

  async function apiInvoke(cmd, args) {
    if (tauriInvoke) {
      return tauriInvoke(cmd, args);
    }
    switch (cmd) {
      case 'get_env':
        return { os: 'windows', backdrop: true };
      case 'get_settings':
        return { ...mockSettings };
      case 'set_settings':
        mockSettings = { ...mockSettings, ...(args && args.settings ? args.settings : {}) };
        return { ...mockSettings };
      case 'get_usage':
        return createMockSnapshot();
      case 'open_url':
        if (args && args.url) window.open(args.url, '_blank', 'noopener,noreferrer');
        return null;
      case 'minimize_window':
      case 'hide_window':
        return null;
      default:
        return null;
    }
  }

  // DOM references
  const rootEl = document.documentElement;
  const cardEl = document.querySelector('.card');
  const wordmarkEl = document.getElementById('wordmark');
  const wmTextEl = document.getElementById('wm-text');
  const statusDotEl = document.getElementById('status-dot');
  const statusTextEl = document.getElementById('status-text');
  const langToggle = document.getElementById('lang-toggle');
  const langBtns = {
    tr: document.getElementById('lang-tr'),
    en: document.getElementById('lang-en'),
  };
  const themeBtn = document.getElementById('theme-btn');
  const themeIcons = {
    system: document.getElementById('icon-theme-system'),
    dark: document.getElementById('icon-theme-dark'),
    light: document.getElementById('icon-theme-light'),
  };
  const refreshBtn = document.getElementById('refresh-btn');
  const minimizeBtn = document.getElementById('minimize-btn');
  const hideBtn = document.getElementById('hide-btn');
  const autoRefreshSwitch = document.getElementById('auto-refresh-switch');
  const autoRefreshLabel = document.getElementById('auto-refresh-label');
  const intervalBtn = document.getElementById('interval-btn');
  const showTokensSwitch = document.getElementById('show-tokens-switch');
  const showTokensLabel = document.getElementById('show-tokens-label');
  const githubLink = document.getElementById('github-link');
  const siteLink = document.getElementById('site-link');

  const gaugeEls = {};
  for (const id of TOOL_ORDER) {
    const el = document.querySelector(`.gauge-item[data-tool="${id}"]`);
    const progressEl = el.querySelector('.ring-progress');
    progressEl.style.strokeDasharray = `${RING_CIRCUMFERENCE} ${RING_CIRCUMFERENCE}`;
    progressEl.style.strokeDashoffset = `${RING_CIRCUMFERENCE}`;
    gaugeEls[id] = {
      root: el,
      progress: progressEl,
      percent: el.querySelector('.ring-percent'),
      name: el.querySelector('.tool-name'),
      summary: el.querySelector('.tool-summary'),
      meta: el.querySelector('.tool-meta'),
      metaSession: el.querySelector('.meta-session'),
      metaGeneral: el.querySelector('.meta-general'),
      metaDetails: el.querySelector('.meta-details'),
    };
  }

  // Application state
  let settings = {
    theme: 'system',
    lang: 'auto',
    auto_refresh: true,
    refresh_secs: 30,
    show_tokens: false,
  };
  let snapshot = null;
  let paused = hasTauri && document.hidden;
  let refreshing = false;
  let ageTimerId = null;
  let animFrame1 = null;
  let animFrame2 = null;

  if (paused) {
    rootEl.dataset.paused = '1';
  }

  const colorSchemeMedia = window.matchMedia('(prefers-color-scheme: dark)');

  function trimDecimal(str) {
    return str.replace(/\.0+$/, '').replace(/(\.\d*[1-9])0+$/, '$1');
  }

  function fmt(value) {
    const n = Number(value);
    if (!Number.isFinite(n) || n <= 0) return '0';
    if (n < 1000) return String(Math.round(n));
    if (n < 1_000_000) {
      const k = n / 1000;
      if (k >= 999.95) return '1M';
      return `${trimDecimal(k.toFixed(1))}k`;
    }
    if (n < 1_000_000_000) {
      const m = n / 1_000_000;
      if (m >= 999.95) return '1B';
      const decimals = m < 10 ? 2 : 1;
      return `${trimDecimal(m.toFixed(decimals))}M`;
    }
    const b = n / 1_000_000_000;
    return `${trimDecimal(b.toFixed(2))}B`;
  }

  function buildSettingsPayload(src) {
    return {
      theme: THEME_CYCLE.includes(src.theme) ? src.theme : 'system',
      lang: src.lang === 'tr' || src.lang === 'en' || src.lang === 'auto' ? src.lang : 'auto',
      auto_refresh: Boolean(src.auto_refresh),
      refresh_secs: src.refresh_secs === 15 ? 15 : 30,
      show_tokens: Boolean(src.show_tokens),
    };
  }

  function fmtAge(elapsedSecs) {
    if (elapsedSecs < 60) return t('age.s', { n: elapsedSecs });
    if (elapsedSecs < 3600) return t('age.m', { n: Math.floor(elapsedSecs / 60) });
    return t('age.h', { n: Math.floor(elapsedSecs / 3600) });
  }

  function resolveTheme(mode) {
    if (mode === 'dark' || mode === 'light') return mode;
    return colorSchemeMedia.matches ? 'dark' : 'light';
  }

  function applyLanguage() {
    const active = setLang(settings);
    for (const code of Object.keys(langBtns)) {
      if (langBtns[code]) {
        langBtns[code].setAttribute('aria-pressed', String(code === active));
      }
    }
    const langTitle = t('btn.lang');
    if (langToggle) {
      langToggle.title = langTitle;
      langToggle.setAttribute('aria-label', langTitle);
    }

    const refreshTitle = t('btn.refresh');
    refreshBtn.title = refreshTitle;
    refreshBtn.setAttribute('aria-label', refreshTitle);

    const minTitle = t('btn.minimize');
    minimizeBtn.title = minTitle;
    minimizeBtn.setAttribute('aria-label', minTitle);

    const hideTitle = t('btn.hide');
    hideBtn.title = hideTitle;
    hideBtn.setAttribute('aria-label', hideTitle);

    const autoLabel = t('footer.autoRefresh');
    autoRefreshLabel.textContent = autoLabel;
    autoRefreshSwitch.setAttribute('aria-label', autoLabel);
    intervalBtn.title = t('footer.intervalTitle');

    const tokensLabel = t('footer.showTokens');
    showTokensLabel.textContent = tokensLabel;
    showTokensSwitch.setAttribute('aria-label', tokensLabel);
  }

  function applyTheme() {
    const mode = THEME_CYCLE.includes(settings.theme) ? settings.theme : 'system';
    rootEl.dataset.theme = resolveTheme(mode);

    for (const key of THEME_CYCLE) {
      themeIcons[key].hidden = key !== mode;
    }
    const themeLabel = t('theme.label', { mode: t(`theme.${mode}`) });
    themeBtn.title = themeLabel;
    themeBtn.setAttribute('aria-label', themeLabel);
  }

  function layoutWordmark() {
    if (!wordmarkEl || !wmTextEl || !statusDotEl) return;
    try {
      const box = wmTextEl.getBBox();
      if (!box || box.width <= 0) return;
      const dotX = Math.round((box.x + box.width + 3.2) * 10) / 10;
      const totalW = Math.ceil(dotX + 3.5);
      statusDotEl.setAttribute('cx', String(dotX));
      wordmarkEl.setAttribute('viewBox', `0 0 ${totalW} 22`);
      wordmarkEl.style.width = `${totalW}px`;
    } catch {
      // Keep static fallback geometry
    }
  }

  function applySettingsUI() {
    applyLanguage();
    applyTheme();
    autoRefreshSwitch.setAttribute('aria-checked', String(Boolean(settings.auto_refresh)));
    intervalBtn.textContent = `(${settings.refresh_secs === 15 ? 15 : 30}s)`;
    showTokensSwitch.setAttribute('aria-checked', String(Boolean(settings.show_tokens)));
    cardEl.classList.toggle('show-tokens', Boolean(settings.show_tokens));
    updateStatusLabel();
    if (snapshot) {
      renderSnapshot(snapshot, false);
    }
  }

  function updateStatusLabel() {
    if (!snapshot || !snapshot.updated_at) {
      statusDotEl.classList.remove('stale');
      statusTextEl.textContent = `${t('status.connected')} · ${fmtAge(0)}`;
      return;
    }
    const elapsedMs = Math.max(0, Date.now() - snapshot.updated_at);
    const elapsedSecs = Math.floor(elapsedMs / 1000);
    const thresholdMs = (settings.refresh_secs === 15 ? 15 : 30) * 2 * 1000;
    const isStale = elapsedMs >= thresholdMs;

    statusDotEl.classList.toggle('stale', isStale);
    const prefix = isStale ? t('status.stale') : t('status.connected');
    statusTextEl.textContent = `${prefix} · ${fmtAge(elapsedSecs)}`;
  }

  function cancelPendingAnim() {
    if (animFrame1 !== null) {
      cancelAnimationFrame(animFrame1);
      animFrame1 = null;
    }
    if (animFrame2 !== null) {
      cancelAnimationFrame(animFrame2);
      animFrame2 = null;
    }
  }

  function stopAgeTimer() {
    if (ageTimerId !== null) {
      clearInterval(ageTimerId);
      ageTimerId = null;
    }
  }

  function startAgeTimer() {
    stopAgeTimer();
    if (paused) return;
    ageTimerId = setInterval(updateStatusLabel, 1000);
  }

  function setRingOffset(progressEl, percent, showArc) {
    if (!showArc || percent <= 0) {
      progressEl.classList.add('empty');
      progressEl.style.strokeDashoffset = `${RING_CIRCUMFERENCE}`;
      return;
    }
    const clamped = Math.max(0, Math.min(100, percent));
    const offset = RING_CIRCUMFERENCE * (1 - clamped / 100);
    progressEl.classList.remove('empty');
    progressEl.style.strokeDashoffset = `${offset}`;
  }

  function renderSnapshot(data, replayFromZero) {
    if (!data || !Array.isArray(data.tools)) return;
    snapshot = data;
    updateStatusLabel();

    const byId = new Map();
    for (const t of data.tools) {
      if (t && t.id) byId.set(t.id, t);
    }

    const targets = [];

    for (const id of TOOL_ORDER) {
      const ui = gaugeEls[id];
      const tool = byId.get(id);
      if (!tool) continue;

      if (tool.name) ui.name.textContent = tool.name;

      const installed = Boolean(tool.installed);
      const hasData = installed && Boolean(tool.has_data);

      ui.root.classList.toggle('not-installed', !installed);

      if (!installed) {
        delete ui.root.dataset.level;
        ui.percent.textContent = '—';
        ui.summary.textContent = t('state.notInstalled');
        ui.meta.hidden = true;
        targets.push({ progress: ui.progress, percent: 0, showArc: false });
        continue;
      }

      if (!hasData) {
        delete ui.root.dataset.level;
        ui.percent.textContent = '0%';
        ui.summary.textContent = t('state.noUsage');
        targets.push({ progress: ui.progress, percent: 0, showArc: false });
      } else {
        const pct = typeof tool.percent === 'number' && Number.isFinite(tool.percent)
          ? Math.max(0, Math.min(999, tool.percent))
          : 0;
        const displayPct = Math.round(pct);
        ui.percent.textContent = `${displayPct}%`;
        if (displayPct >= 100) {
          ui.root.dataset.level = 'danger';
        } else if (displayPct >= 80) {
          ui.root.dataset.level = 'warn';
        } else {
          delete ui.root.dataset.level;
        }
        const used = tool.session ? tool.session.used : 0;
        const limit = tool.session ? tool.session.limit : 0;
        const unitKey = tool.unit === 'requests' ? 'unit.requests' : 'unit.tokens';
        ui.summary.textContent = `${fmt(used)} / ${fmt(limit)} ${t(unitKey)}`;
        targets.push({ progress: ui.progress, percent: Math.min(pct, 100), showArc: pct > 0 });
      }

      const hasGeneral = Boolean(tool.general && tool.general.used > 0);
      if (settings.show_tokens && (hasData || hasGeneral)) {
        const sUsed = tool.session ? tool.session.used : 0;
        const sRem = tool.session ? tool.session.remaining : 0;
        const gUsed = tool.general ? tool.general.used : 0;
        ui.metaSession.textContent = t('meta.session', { used: fmt(sUsed), left: fmt(sRem) });
        ui.metaGeneral.textContent = t('meta.general', { total: fmt(gUsed) });

        if (tool.details) {
          const dIn = tool.details.input || 0;
          const dOut = tool.details.output || 0;
          const dCache = (tool.details.cache_read || 0) + (tool.details.cache_create || 0);
          ui.metaDetails.textContent = t('meta.details', { in: fmt(dIn), out: fmt(dOut), cache: fmt(dCache) });
          ui.metaDetails.hidden = false;
        } else {
          ui.metaDetails.hidden = true;
        }
        ui.meta.hidden = false;
      } else {
        ui.meta.hidden = true;
      }
    }

    if (paused) {
      for (const item of targets) {
        setRingOffset(item.progress, item.percent, item.showArc);
      }
      return;
    }

    if (replayFromZero) {
      cancelPendingAnim();
      for (const item of targets) {
        item.progress.classList.add('no-transition');
        item.progress.classList.add('empty');
        item.progress.style.strokeDashoffset = `${RING_CIRCUMFERENCE}`;
      }
      animFrame1 = requestAnimationFrame(() => {
        animFrame1 = null;
        if (paused) return;
        for (const item of targets) {
          item.progress.classList.remove('no-transition');
        }
        animFrame2 = requestAnimationFrame(() => {
          animFrame2 = null;
          if (paused) return;
          for (const item of targets) {
            setRingOffset(item.progress, item.percent, item.showArc);
          }
        });
      });
    } else {
      for (const item of targets) {
        setRingOffset(item.progress, item.percent, item.showArc);
      }
    }
  }

  async function persistSettings(patch) {
    const next = buildSettingsPayload({ ...settings, ...patch });
    settings = next;
    applySettingsUI();
    layoutWordmark();
    if (document.fonts && document.fonts.ready) {
      document.fonts.ready.then(layoutWordmark).catch(() => {});
    }
    try {
      const saved = await apiInvoke('set_settings', { settings: next });
      if (saved) {
        settings = buildSettingsPayload({ ...settings, ...saved });
        applySettingsUI();
        layoutWordmark();
        if (document.fonts && document.fonts.ready) {
          document.fonts.ready.then(layoutWordmark).catch(() => {});
        }
      }
    } catch {
      // Keep local UI state if backend persistence fails
    }
  }

  async function refreshUsage(replayFromZero) {
    if (refreshing) return;
    refreshing = true;
    refreshBtn.classList.add('spinning');
    try {
      const data = await apiInvoke('get_usage');
      if (data) {
        renderSnapshot(data, replayFromZero);
      }
    } catch {
      // Preserve last known snapshot on scan error
    } finally {
      refreshing = false;
      refreshBtn.classList.remove('spinning');
    }
  }

  function handleHidden() {
    paused = true;
    cancelPendingAnim();
    stopAgeTimer();
    rootEl.dataset.paused = '1';
  }

  function handleShown() {
    paused = false;
    delete rootEl.dataset.paused;
    applyTheme();
    layoutWordmark();
    if (snapshot) {
      renderSnapshot(snapshot, true);
    }
    startAgeTimer();
  }

  // Event bindings
  colorSchemeMedia.addEventListener('change', () => {
    if (settings.theme === 'system') {
      applyTheme();
    }
  });

  for (const [langCode, btn] of Object.entries(langBtns)) {
    if (btn) {
      btn.addEventListener('click', () => {
        if (settings.lang === langCode) return;
        persistSettings({ lang: langCode });
      });
    }
  }

  themeBtn.addEventListener('click', () => {
    const idx = THEME_CYCLE.indexOf(settings.theme);
    const nextTheme = THEME_CYCLE[(idx + 1) % THEME_CYCLE.length];
    persistSettings({ theme: nextTheme });
  });

  refreshBtn.addEventListener('click', () => {
    refreshUsage(false);
  });

  minimizeBtn.addEventListener('click', () => {
    apiInvoke('minimize_window');
  });

  hideBtn.addEventListener('click', () => {
    apiInvoke('hide_window');
  });

  const toggleAutoRefresh = () => {
    persistSettings({ auto_refresh: !settings.auto_refresh });
  };
  autoRefreshSwitch.addEventListener('click', toggleAutoRefresh);
  autoRefreshLabel.addEventListener('click', toggleAutoRefresh);

  intervalBtn.addEventListener('click', () => {
    const nextSecs = settings.refresh_secs === 30 ? 15 : 30;
    persistSettings({ refresh_secs: nextSecs });
  });

  const toggleShowTokens = () => {
    persistSettings({ show_tokens: !settings.show_tokens });
  };
  showTokensSwitch.addEventListener('click', toggleShowTokens);
  showTokensLabel.addEventListener('click', toggleShowTokens);

  githubLink.addEventListener('click', () => {
    apiInvoke('open_url', { url: ALLOWED_URLS.github });
  });

  siteLink.addEventListener('click', () => {
    apiInvoke('open_url', { url: ALLOWED_URLS.site });
  });

  document.addEventListener('contextmenu', (e) => {
    e.preventDefault();
  });

  async function init() {
    try {
      const [env, loadedSettings] = await Promise.all([
        apiInvoke('get_env'),
        apiInvoke('get_settings'),
      ]);
      if (env && env.backdrop === false) {
        rootEl.dataset.backdrop = 'none';
      }
      if (loadedSettings) {
        settings = buildSettingsPayload({ ...settings, ...loadedSettings });
      }
    } catch {
      // Proceed with defaults
    }

    applySettingsUI();
    layoutWordmark();
    if (document.fonts && document.fonts.ready) {
      document.fonts.ready.then(layoutWordmark).catch(() => {});
    }

    if (tauriListen) {
      await Promise.all([
        tauriListen('usage://update', (event) => {
          if (event && event.payload) {
            const replaying = animFrame1 !== null || animFrame2 !== null;
            renderSnapshot(event.payload, replaying);
          }
        }),
        tauriListen('window://shown', () => {
          handleShown();
        }),
        tauriListen('window://hidden', () => {
          handleHidden();
        }),
        tauriListen('settings://changed', (event) => {
          if (event && event.payload) {
            settings = buildSettingsPayload({ ...settings, ...event.payload });
            applySettingsUI();
            layoutWordmark();
            if (document.fonts && document.fonts.ready) {
              document.fonts.ready.then(layoutWordmark).catch(() => {});
            }
          }
        }),
      ]);
    }

    await refreshUsage(!paused);
    if (!paused) {
      startAgeTimer();
    }
  }

  init();
})();
