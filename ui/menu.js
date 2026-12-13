(() => {
  'use strict';

  const TOOL_META = [
    { id: 'claude', shortName: 'Claude' },
    { id: 'gemini', shortName: 'Gemini' },
    { id: 'codex', shortName: 'Codex' },
  ];

  const hasTauri = Boolean(window.__TAURI__ && window.__TAURI__.core && window.__TAURI__.event);
  const tauriInvoke = hasTauri ? window.__TAURI__.core.invoke : null;
  const tauriListen = hasTauri ? window.__TAURI__.event.listen : null;

  const rootEl = document.documentElement;
  const menuEl = document.getElementById('menu');
  const toolsEl = document.getElementById('menu-tools');
  const sepEl = document.getElementById('menu-sep');
  const exitBtn = document.getElementById('exit-btn');

  const colorSchemeMedia = window.matchMedia('(prefers-color-scheme: dark)');
  let themeMode = 'system';
  let langMode = 'auto';

  function createMockSnapshot() {
    return {
      updated_at: Date.now() - 14000,
      tools: [
        { id: 'claude', name: 'Claude Code', installed: true, has_data: true, unit: 'tokens', percent: 68 },
        { id: 'gemini', name: 'Gemini CLI', installed: true, has_data: true, unit: 'requests', percent: 34 },
        { id: 'codex', name: 'Codex CLI', installed: true, has_data: true, unit: 'tokens', percent: 21 },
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
        return {
          theme: 'dark',
          lang: 'auto',
          auto_refresh: true,
          refresh_secs: 30,
          show_tokens: false,
        };
      case 'menu_resize':
      case 'hide_menu':
      case 'exit_app':
        return null;
      default:
        return null;
    }
  }

  function resolveTheme(mode) {
    if (mode === 'dark' || mode === 'light') return mode;
    return colorSchemeMedia.matches ? 'dark' : 'light';
  }

  function applyTheme(mode) {
    if (mode === 'system' || mode === 'dark' || mode === 'light') {
      themeMode = mode;
    }
    rootEl.dataset.theme = resolveTheme(themeMode);
  }

  function applyLanguage(lang) {
    if (lang === 'auto' || lang === 'tr' || lang === 'en') {
      langMode = lang;
    }
    setLang(langMode);
    exitBtn.textContent = t('menu.exit');
  }

  function renderMenu(snapshot) {
    const byId = new Map();
    if (snapshot && Array.isArray(snapshot.tools)) {
      for (const tool of snapshot.tools) {
        if (tool && tool.id) byId.set(tool.id, tool);
      }
    }

    const frag = document.createDocumentFragment();
    let count = 0;

    for (const meta of TOOL_META) {
      const tool = byId.get(meta.id);
      if (!tool || tool.installed !== true || tool.percent === null || typeof tool.percent !== 'number' || !Number.isFinite(tool.percent)) {
        continue;
      }

      const pct = Math.round(Math.max(0, Math.min(999, tool.percent)));

      const row = document.createElement('div');
      row.className = 'menu-row';
      row.dataset.tool = meta.id;
      if (pct >= 100) {
        row.dataset.level = 'danger';
      } else if (pct >= 80) {
        row.dataset.level = 'warn';
      }

      const dot = document.createElement('span');
      dot.className = 'menu-dot';
      dot.setAttribute('aria-hidden', 'true');

      const label = document.createElement('span');
      label.className = 'menu-label';

      const nameEl = document.createElement('span');
      nameEl.className = 'menu-name';
      nameEl.textContent = `${meta.shortName}:\u00A0`;

      const pctEl = document.createElement('span');
      pctEl.className = 'menu-pct';
      pctEl.textContent = `%${pct}`;

      label.appendChild(nameEl);
      label.appendChild(pctEl);
      row.appendChild(dot);
      row.appendChild(label);
      frag.appendChild(row);
      count++;
    }

    toolsEl.replaceChildren(frag);
    sepEl.hidden = count === 0;

    const measured = menuEl ? menuEl.getBoundingClientRect().height : 0;
    const height = Math.ceil(measured > 0 ? measured : document.documentElement.scrollHeight);
    apiInvoke('menu_resize', { height }).catch(() => {});
  }

  colorSchemeMedia.addEventListener('change', () => {
    if (themeMode === 'system') {
      applyTheme('system');
    }
  });

  exitBtn.addEventListener('click', () => {
    apiInvoke('exit_app');
  });

  document.addEventListener('keydown', (e) => {
    if (e.key === 'Escape') {
      e.preventDefault();
      apiInvoke('hide_menu');
    }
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
      if (loadedSettings && loadedSettings.theme) {
        applyTheme(loadedSettings.theme);
      } else {
        applyTheme('system');
      }
      applyLanguage(loadedSettings && loadedSettings.lang ? loadedSettings.lang : 'auto');
    } catch {
      applyTheme('system');
      applyLanguage('auto');
    }

    if (tauriListen) {
      await Promise.all([
        tauriListen('menu://data', (event) => {
          renderMenu(event ? event.payload : null);
        }),
        tauriListen('settings://changed', (event) => {
          if (event && event.payload) {
            if (event.payload.theme) {
              applyTheme(event.payload.theme);
            }
            if (event.payload.lang) {
              applyLanguage(event.payload.lang);
            }
          }
        }),
      ]);
    } else {
      renderMenu(createMockSnapshot());
    }
  }

  init();
})();
