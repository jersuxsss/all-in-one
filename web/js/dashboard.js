/* All In One — Dashboard */
(function () {
  'use strict';

  document.documentElement.classList.remove('no-js');

  var $ = function (sel, ctx) { return (ctx || document).querySelector(sel); };
  var $$ = function (sel, ctx) { return Array.prototype.slice.call((ctx || document).querySelectorAll(sel)); };

  var TOKEN_KEY = 'aio_dashboard_token';
  var token = '';
  try { token = localStorage.getItem(TOKEN_KEY) || ''; } catch (err) { token = ''; }

  var config = null;
  var defaults = null;
  var overview = null;
  var auditEntries = [];
  var allCommands = [];
  var dirty = false;
  var saving = false;
  var setupRequired = false;
  var activeView = 'overview';
  var cmdSearch = '';

  var VIEW_META = {
    overview: { title: 'Resumen', crumb: 'RESUMEN' },
    site: { title: 'Sitio', crumb: 'SITIO PÚBLICO' },
    commands: { title: 'Comandos', crumb: 'COMANDOS' },
    support: { title: 'Soporte y tickets', crumb: 'SOPORTE Y TICKETS' },
    content: { title: 'Contenido', crumb: 'CONTENIDO EDITORIAL' },
    appearance: { title: 'Apariencia', crumb: 'APARIENCIA' },
    security: { title: 'Seguridad', crumb: 'SEGURIDAD' },
    audit: { title: 'Auditoría', crumb: 'AUDITORÍA' }
  };

  var STAT_KEYS = [
    'commands_available', 'commands_total', 'servers', 'members', 'unique_members',
    'uptime_seconds', 'commands_run', 'interactions', 'messages_sent', 'polls',
    'reminders', 'notes', 'todos', 'game_wins', 'game_losses', 'game_ties', 'wyr_votes', 'version'
  ];

  function esc(value) {
    return String(value == null ? '' : value)
      .replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;')
      .replace(/"/g, '&quot;').replace(/'/g, '&#39;');
  }

  function pad(num, len) { return String(num).padStart(len || 2, '0'); }

  function getPath(obj, path) {
    var parts = path.split('.');
    var cur = obj;
    for (var i = 0; i < parts.length; i++) {
      if (cur == null) return undefined;
      cur = cur[parts[i]];
    }
    return cur;
  }

  function setPath(obj, path, value) {
    var parts = path.split('.');
    var cur = obj;
    for (var i = 0; i < parts.length - 1; i++) {
      var key = parts[i];
      if (cur[key] == null || typeof cur[key] !== 'object') {
        cur[key] = /^\d+$/.test(parts[i + 1]) ? [] : {};
      }
      cur = cur[key];
    }
    cur[parts[parts.length - 1]] = value;
  }

  function clone(value) { return JSON.parse(JSON.stringify(value)); }

  function formatNumber(value) {
    var num = Number(value);
    if (!isFinite(num)) return String(value == null ? '—' : value);
    try { return new Intl.NumberFormat('es-ES').format(num); }
    catch (err) { return String(num); }
  }

  function formatDuration(totalSeconds) {
    var seconds = Math.max(0, Math.floor(Number(totalSeconds) || 0));
    var days = Math.floor(seconds / 86400);
    var hours = Math.floor((seconds % 86400) / 3600);
    var minutes = Math.floor((seconds % 3600) / 60);
    if (days > 0) return days + 'd ' + hours + 'h';
    if (hours > 0) return hours + 'h ' + minutes + 'min';
    if (minutes > 0) return minutes + ' min';
    return seconds + 's';
  }

  function formatTime(ts) {
    if (!ts) return '—';
    try {
      return new Date(ts * 1000).toLocaleString('es-ES', { day: '2-digit', month: 'short', hour: '2-digit', minute: '2-digit' });
    } catch (err) { return String(ts); }
  }

  function toHex6(value) {
    var raw = String(value || '').trim();
    if (!/^#[0-9a-fA-F]{3}([0-9a-fA-F]{3})?$/.test(raw)) return null;
    if (raw.length === 4) {
      return '#' + raw.charAt(1) + raw.charAt(1) + raw.charAt(2) + raw.charAt(2) + raw.charAt(3) + raw.charAt(3);
    }
    return raw.toLowerCase();
  }

  function toast(message, kind) {
    var wrap = $('#toasts');
    if (!wrap) return;
    var el = document.createElement('div');
    el.className = 'toast' + (kind ? ' toast--' + kind : '');
    el.textContent = String(message || '');
    wrap.appendChild(el);
    setTimeout(function () {
      el.style.opacity = '0';
      el.style.transition = 'opacity .25s';
      setTimeout(function () { if (el.parentNode) el.parentNode.removeChild(el); }, 260);
    }, 3600);
  }

  function copyText(value, label) {
    function done() { toast('Copiado: ' + (label || value), 'ok'); }
    function fallback() {
      try {
        var area = document.createElement('textarea');
        area.value = value;
        area.style.position = 'fixed';
        area.style.opacity = '0';
        document.body.appendChild(area);
        area.select();
        var ok = document.execCommand('copy');
        document.body.removeChild(area);
        if (ok) done(); else toast('Copia manual: ' + value, 'error');
      } catch (err) { toast('Copia manual: ' + value, 'error'); }
    }
    if (navigator.clipboard && navigator.clipboard.writeText) {
      navigator.clipboard.writeText(value).then(done).catch(fallback);
    } else fallback();
  }

  /* ---------- API ---------- */

  async function api(path, options) {
    options = options || {};
    var headers = Object.assign({ Accept: 'application/json' }, options.headers || {});
    if (options.body != null && !headers['Content-Type']) headers['Content-Type'] = 'application/json';
    if (token) headers.Authorization = 'Bearer ' + token;
    var response;
    try {
      response = await fetch(path, { method: options.method || 'GET', headers: headers, body: options.body });
    } catch (err) {
      throw new Error('No se pudo conectar con el servidor.');
    }
    var text = await response.text();
    var data = null;
    if (text) { try { data = JSON.parse(text); } catch (err) { data = null; } }
    if (response.status === 401 && token && path !== '/api/auth/login' && path !== '/api/auth/setup') {
      clearToken();
      showAuthScreen({ setup_required: false });
      throw new Error((data && data.error) || 'La sesión ha caducado. Vuelve a entrar.');
    }
    if (!response.ok) {
      var error = new Error((data && (data.error || data.message)) || ('Error HTTP ' + response.status));
      error.status = response.status;
      throw error;
    }
    return data;
  }

  function clearToken() {
    token = '';
    try { localStorage.removeItem(TOKEN_KEY); } catch (err) { /* ignore */ }
  }

  function setBusy(selector, busy) {
    var el = typeof selector === 'string' ? $(selector) : selector;
    if (el) el.disabled = !!busy;
  }

  /* ---------- Auth ---------- */

  function setAuthError(message) {
    var el = $('#auth-error');
    if (!el) return;
    if (!message) { el.hidden = true; el.textContent = ''; return; }
    el.textContent = message;
    el.hidden = false;
  }

  function setAuthBusy(busy) {
    var btn = $('#auth-submit');
    if (btn) btn.disabled = !!busy;
  }

  function showAuthScreen(status) {
    status = status || {};
    setupRequired = !!status.setup_required;
    var screen = $('#auth-screen');
    var app = $('#app');
    if (screen) screen.hidden = false;
    if (app) app.hidden = true;
    $('#auth-mode').textContent = setupRequired ? 'PRIMER ARRANQUE · CONFIGURACIÓN' : 'ACCESO PRIVADO · SESIÓN SEGURA';
    $('#auth-title').textContent = setupRequired ? 'Crea la llave del archivo.' : 'Entrar al dashboard';
    $('#auth-sub').textContent = setupRequired
      ? 'Define la contraseña de administración. Se guardará cifrada y solo tú la conocerás.'
      : 'Introduce la contraseña de administración para continuar.';
    $('#field-confirm').hidden = !setupRequired;
    $('#auth-password').setAttribute('autocomplete', setupRequired ? 'new-password' : 'current-password');
    $('#auth-submit').querySelector('span').textContent = setupRequired ? 'CREAR CONTRASEÑA Y ENTRAR' : 'ENTRAR';
    $('#auth-note').textContent = setupRequired
      ? 'Mínimo 8 caracteres · se guarda como hash con sal en la base de datos.'
      : 'Sesión privada · la contraseña nunca se guarda en claro.';
    setAuthError('');
    $('#auth-password').value = '';
    $('#auth-confirm').value = '';
    setAuthBusy(false);
  }

  async function checkAuthStatus() {
    try {
      var headers = {};
      if (token) headers.Authorization = 'Bearer ' + token;
      var response = await fetch('/api/auth/status', { headers: headers });
      var data = await response.json();
      if (data.authenticated && token) {
        showApp();
        await loadAll();
      } else {
        if (token) clearToken();
        showAuthScreen(data);
      }
    } catch (err) {
      showAuthScreen({ setup_required: false });
      setAuthError('No se pudo conectar con el servidor.');
    }
  }

  async function handleAuthSubmit(event) {
    event.preventDefault();
    var password = $('#auth-password').value;
    var confirm = $('#auth-confirm').value;
    setAuthError('');
    if (!password) { setAuthError('Introduce la contraseña.'); return; }
    if (setupRequired) {
      if (password.length < 8) { setAuthError('La contraseña debe tener al menos 8 caracteres.'); return; }
      if (password !== confirm) { setAuthError('Las contraseñas no coinciden.'); return; }
    }
    setAuthBusy(true);
    try {
      var path = setupRequired ? '/api/auth/setup' : '/api/auth/login';
      var response = await fetch(path, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ password: password })
      });
      var data = {};
      try { data = await response.json(); } catch (err) { data = {}; }
      if (!response.ok) {
        setAuthError(data.error || 'No se pudo iniciar sesión.');
        setAuthBusy(false);
        return;
      }
      token = data.token;
      try { localStorage.setItem(TOKEN_KEY, token); } catch (err) { /* ignore */ }
      $('#auth-password').value = '';
      $('#auth-confirm').value = '';
      setAuthBusy(false);
      showApp();
      await loadAll();
    } catch (err) {
      setAuthError('No se pudo conectar con el servidor.');
      setAuthBusy(false);
    }
  }

  async function logout() {
    if (dirty && !window.confirm('Hay cambios sin guardar. ¿Cerrar sesión igualmente?')) return;
    try {
      if (token) await fetch('/api/auth/logout', { method: 'POST', headers: { Authorization: 'Bearer ' + token } });
    } catch (err) { /* ignore */ }
    clearToken();
    dirty = false;
    config = null;
    overview = null;
    showAuthScreen({ setup_required: false });
    checkAuthStatus();
  }

  /* ---------- App shell ---------- */

  function showApp() {
    $('#auth-screen').hidden = true;
    $('#app').hidden = false;
    closeSidebar();
    var hash = (window.location.hash || '').replace('#', '');
    if (VIEW_META[hash]) activeView = hash;
    switchView(activeView, true);
  }

  function switchView(view, silent) {
    if (!VIEW_META[view]) view = 'overview';
    activeView = view;
    $$('.view').forEach(function (section) {
      section.classList.toggle('is-active', section.getAttribute('data-view') === view);
    });
    $$('.nav-item').forEach(function (btn) {
      btn.classList.toggle('is-active', btn.getAttribute('data-view-btn') === view);
    });
    $('#page-title').textContent = VIEW_META[view].title;
    $('#crumb').textContent = VIEW_META[view].crumb;
    document.title = VIEW_META[view].title + ' — All In One Dashboard';
    if (!silent) {
      try { history.replaceState(null, '', '#' + view); } catch (err) { /* ignore */ }
    }
    closeSidebar();
    window.scrollTo(0, 0);
  }

  function openSidebar() {
    $('#app').classList.add('menu-open');
  }

  function closeSidebar() {
    var app = $('#app');
    if (app) app.classList.remove('menu-open');
  }

  function updateDirtyUI() {
    var pill = $('#dirty-pill');
    var saveBtn = $('#save-btn');
    if (pill) pill.hidden = !dirty;
    if (saveBtn) saveBtn.disabled = !dirty || saving;
  }

  function markDirty() {
    if (!config) return;
    dirty = true;
    updateDirtyUI();
  }

  /* ---------- Load & save ---------- */

  async function loadAll() {
    setBusy('#refresh-btn', true);
    try {
      var results = await Promise.all([
        api('/api/admin/config'),
        api('/api/admin/overview'),
        api('/api/admin/audit')
      ]);
      config = results[0];
      overview = results[1];
      auditEntries = (results[2] && results[2].entries) || [];
      allCommands = (overview && overview.commands) || [];
      dirty = false;
      updateDirtyUI();
      bindInputs();
      renderEditors();
      renderCommandsList();
      renderOverview();
      renderAudit();
      renderSecurityInfo();
      renderSupportLinks();
      switchView(activeView, true);
    } catch (err) {
      if (err.status !== 401) toast(err.message || 'No se pudieron cargar los datos.', 'error');
    } finally {
      setBusy('#refresh-btn', false);
    }
  }

  async function refreshOverview() {
    try {
      var results = await Promise.all([api('/api/admin/overview'), api('/api/admin/audit')]);
      overview = results[0];
      auditEntries = (results[1] && results[1].entries) || [];
      allCommands = (overview && overview.commands) || [];
      renderOverview();
      renderAudit();
      renderSecurityInfo();
      renderSupportLinks();
      if (config) renderCommandsList();
    } catch (err) {
      if (err.status !== 401) console.warn(err);
    }
  }

  async function refreshAudit() {
    try {
      var data = await api('/api/admin/audit');
      auditEntries = (data && data.entries) || [];
      renderAudit();
    } catch (err) {
      if (err.status !== 401) toast(err.message || 'No se pudo cargar la auditoría.', 'error');
    }
  }

  async function saveConfig() {
    if (!config || saving) return false;
    saving = true;
    updateDirtyUI();
    try {
      var data = await api('/api/admin/config', { method: 'PUT', body: JSON.stringify(config) });
      if (data && data.config) config = data.config;
      dirty = false;
      saving = false;
      updateDirtyUI();
      bindInputs();
      renderEditors();
      renderCommandsList();
      renderSupportLinks();
      renderAppearancePreview();
      if (data && data.commands_sync) {
        if (data.commands_sync.ok) {
          toast('Cambios guardados · ' + data.commands_sync.count + ' comandos sincronizados con Matador', 'ok');
        } else {
          toast('Cambios guardados, pero falló la sincronización: ' + (data.commands_sync.error || 'error desconocido'), 'error');
        }
      } else {
        toast('Cambios guardados. La web ya los muestra.', 'ok');
      }
      await refreshOverview();
      return true;
    } catch (err) {
      if (err.status !== 401) toast(err.message || 'No se pudo guardar la configuración.', 'error');
      return false;
    } finally {
      saving = false;
      updateDirtyUI();
    }
  }

  async function refreshAll() {
    if (dirty && !window.confirm('Hay cambios sin guardar. ¿Descartarlos y recargar los datos?')) return;
    await loadAll();
    toast('Datos actualizados.', 'ok');
  }

  /* ---------- Inputs ---------- */

  function syncColorPickers() {
    if (!config) return;
    $$('[data-color-picker]').forEach(function (picker) {
      var path = picker.getAttribute('data-color-picker');
      var six = toHex6(getPath(config, path));
      if (six) picker.value = six;
    });
  }

  function renderAppearancePreview() {
    var preview = $('#palette-preview');
    if (!preview || !config || !config.appearance) return;
    var app = config.appearance;
    var map = { ink: '--pv-ink', cream: '--pv-cream', gold: '--pv-gold', rust: '--pv-rust', teal: '--pv-teal', cobalt: '--pv-cobalt' };
    Object.keys(map).forEach(function (key) {
      var six = toHex6(app[key]);
      if (six) preview.style.setProperty(map[key], six);
    });
  }

  function bindInputs() {
    if (!config) return;
    $$('[data-bind]').forEach(function (el) {
      var value = getPath(config, el.getAttribute('data-bind'));
      if (el.type === 'checkbox') el.checked = !!value;
      else el.value = value == null ? '' : value;
    });
    $$('[data-bind-list]').forEach(function (el) {
      var value = getPath(config, el.getAttribute('data-bind-list'));
      el.value = Array.isArray(value) ? value.join('\n') : '';
    });
    syncColorPickers();
    renderAppearancePreview();
  }

  function updateBoundInput(el) {
    if (!config) return;
    if (el.matches('[data-bind]')) {
      var path = el.getAttribute('data-bind');
      var value = el.type === 'checkbox' ? el.checked : el.value;
      setPath(config, path, value);
      if (el.type !== 'checkbox' && path.indexOf('appearance.') === 0) {
        var six = toHex6(value);
        if (six) {
          var picker = $('[data-color-picker="' + path + '"]');
          if (picker) picker.value = six;
        }
        renderAppearancePreview();
      }
      markDirty();
    } else if (el.matches('[data-bind-list]')) {
      var listPath = el.getAttribute('data-bind-list');
      var list = el.value.split('\n').map(function (line) { return line.trim(); }).filter(Boolean);
      setPath(config, listPath, list);
      markDirty();
    } else if (el.matches('[data-color-picker]')) {
      var colorPath = el.getAttribute('data-color-picker');
      setPath(config, colorPath, el.value);
      var text = $('[data-bind="' + colorPath + '"]');
      if (text) text.value = el.value;
      renderAppearancePreview();
      markDirty();
    }
  }

  /* ---------- Editors ---------- */

  var EDITORS = {
    stats: {
      title: 'Cifra',
      empty: 'Sin tarjetas de cifras. Se ocultará la sección de cifras.',
      create: function () { return { key: 'commands_available', label: 'NUEVA CIFRA', note: '' }; },
      render: function (item, i) {
        var options = STAT_KEYS.map(function (key) {
          return '<option value="' + esc(key) + '"' + (item.key === key ? ' selected' : '') + '>' + esc(key) + '</option>';
        }).join('');
        return '<div class="d-grid">' +
          '<label class="field"><span>DATO</span><select data-bind="content.stats.' + i + '.key">' + options + '</select></label>' +
          '<label class="field"><span>ETIQUETA</span><input type="text" data-bind="content.stats.' + i + '.label" value="' + esc(item.label) + '" maxlength="60"></label>' +
          '<label class="field field--full"><span>NOTA</span><input type="text" data-bind="content.stats.' + i + '.note" value="' + esc(item.note) + '" maxlength="120"></label>' +
        '</div>';
      }
    },
    features: {
      title: 'Función',
      empty: 'Sin tarjetas de funciones.',
      create: function () { return { tag: 'NUEVA · SECCIÓN', title: 'Nueva función', text: '' }; },
      render: function (item, i) {
        return '<div class="d-grid">' +
          '<label class="field"><span>ETIQUETA</span><input type="text" data-bind="content.features.' + i + '.tag" value="' + esc(item.tag) + '" maxlength="60"></label>' +
          '<label class="field"><span>TÍTULO</span><input type="text" data-bind="content.features.' + i + '.title" value="' + esc(item.title) + '" maxlength="120"></label>' +
          '<label class="field field--full"><span>TEXTO</span><textarea data-bind="content.features.' + i + '.text" rows="2" maxlength="600">' + esc(item.text) + '</textarea></label>' +
        '</div>';
      }
    },
    steps: {
      title: 'Paso',
      empty: 'Sin pasos de soporte.',
      create: function () { return { title: 'Nuevo paso', text: '' }; },
      render: function (item, i) {
        return '<div class="d-grid">' +
          '<label class="field"><span>TÍTULO</span><input type="text" data-bind="content.support_steps.' + i + '.title" value="' + esc(item.title) + '" maxlength="120"></label>' +
          '<label class="field field--full"><span>TEXTO</span><textarea data-bind="content.support_steps.' + i + '.text" rows="2" maxlength="600">' + esc(item.text) + '</textarea></label>' +
        '</div>';
      }
    },
    faq: {
      title: 'Pregunta',
      empty: 'Sin preguntas frecuentes.',
      create: function () { return { question: 'Nueva pregunta', answer: 'Nueva respuesta' }; },
      render: function (item, i) {
        return '<div class="d-grid">' +
          '<label class="field field--full"><span>PREGUNTA</span><input type="text" data-bind="content.faq.' + i + '.question" value="' + esc(item.question) + '" maxlength="240"></label>' +
          '<label class="field field--full"><span>RESPUESTA</span><textarea data-bind="content.faq.' + i + '.answer" rows="3" maxlength="1200">' + esc(item.answer) + '</textarea></label>' +
        '</div>';
      }
    },
    changelog: {
      title: 'Versión',
      empty: 'Sin versiones en el registro.',
      create: function () { return { version: 'v0.0.0', date: new Date().toISOString().slice(0, 10), title: 'Nueva versión', items: [] }; },
      render: function (item, i) {
        return '<div class="d-grid">' +
          '<label class="field"><span>VERSIÓN</span><input type="text" data-bind="content.changelog.' + i + '.version" value="' + esc(item.version) + '" maxlength="40"></label>' +
          '<label class="field"><span>FECHA</span><input type="text" data-bind="content.changelog.' + i + '.date" value="' + esc(item.date) + '" maxlength="40"></label>' +
          '<label class="field field--full"><span>TÍTULO</span><input type="text" data-bind="content.changelog.' + i + '.title" value="' + esc(item.title) + '" maxlength="160"></label>' +
          '<label class="field field--full"><span>CAMBIOS (UNA LÍNEA POR CAMBIO)</span><textarea data-bind-list="content.changelog.' + i + '.items" rows="3">' + esc((item.items || []).join('\n')) + '</textarea></label>' +
        '</div>';
      }
    }
  };

  function renderEditor(name) {
    var def = EDITORS[name];
    var wrap = $('#editor-' + name);
    if (!def || !wrap || !config) return;
    var items = (config.content && config.content[name]) || [];
    if (!items.length) {
      wrap.innerHTML = '<div class="editor-empty">' + esc(def.empty) + '</div>';
      return;
    }
    wrap.innerHTML = items.map(function (item, i) {
      return '<div class="editor-item">' +
        '<div class="editor-item__head"><span>' + esc(def.title) + ' ' + pad(i + 1) + '</span>' +
        '<button type="button" class="editor-item__remove" data-editor-remove="' + esc(name) + '" data-index="' + i + '">ELIMINAR ✕</button></div>' +
        def.render(item, i) +
      '</div>';
    }).join('');
  }

  function renderEditors() {
    Object.keys(EDITORS).forEach(renderEditor);
  }

  /* ---------- Commands ---------- */

  function ensureCommandsConfig() {
    if (!config.commands) config.commands = { disabled: [], about: {} };
    if (!Array.isArray(config.commands.disabled)) config.commands.disabled = [];
    if (!config.commands.about || typeof config.commands.about !== 'object') config.commands.about = {};
  }

  function renderCommandsList() {
    var wrap = $('#commands-admin-list');
    if (!wrap || !config) return;
    ensureCommandsConfig();
    var commands = allCommands || [];
    var disabled = config.commands.disabled;
    var abouts = config.commands.about;
    var query = cmdSearch.trim().toLowerCase();
    var list = commands.filter(function (cmd) {
      if (!query) return true;
      var haystack = [cmd.name, cmd.category_label, cmd.category, cmd.default_about, abouts[cmd.name] || ''].join(' ').toLowerCase();
      return haystack.indexOf(query) !== -1;
    });
    var disabledCount = commands.filter(function (cmd) { return disabled.indexOf(cmd.name) !== -1; }).length;
    var stats = $('#cmd-stats');
    if (stats) stats.textContent = (commands.length - disabledCount) + ' activos · ' + disabledCount + ' desactivados · ' + commands.length + ' en total';
    if (!list.length) {
      wrap.innerHTML = '<div class="cmd-empty">NO HAY COMANDOS QUE COINCIDAN CON LA BÚSQUEDA.</div>';
      return;
    }
    wrap.innerHTML = list.map(function (cmd) {
      var enabled = disabled.indexOf(cmd.name) === -1;
      var custom = abouts[cmd.name] || '';
      var fallback = cmd.default_about || cmd.about || '';
      var index = commands.indexOf(cmd);
      return '<article class="cmd-row' + (enabled ? '' : ' is-disabled') + '" data-command-row="' + esc(cmd.name) + '">' +
        '<div class="cmd-row__main">' +
          '<span class="cmd-row__num">' + pad(index + 1) + '</span>' +
          '<div style="min-width:0"><h3 class="cmd-row__name"><span>/</span>' + esc(cmd.name) + '</h3>' +
          '<span class="cmd-row__meta">' + esc(cmd.category_label || cmd.category || '') + '</span></div>' +
        '</div>' +
        '<div class="cmd-row__about">' +
          '<input type="text" data-command-about="' + esc(cmd.name) + '" value="' + esc(custom) + '" placeholder="' + esc(fallback) + '" maxlength="300" aria-label="Descripción de /' + esc(cmd.name) + '">' +
          '<small>' + esc(cmd.usage || ('/' + cmd.name)) + (custom ? ' · descripción personalizada' : ' · descripción por defecto') + '</small>' +
        '</div>' +
        '<div class="cmd-row__side">' +
          '<label class="switch-row" title="Activar o desactivar comando">' +
            '<input type="checkbox" data-command-toggle="' + esc(cmd.name) + '"' + (enabled ? ' checked' : '') + '>' +
            '<span class="switch"></span><span><strong data-command-state>' + (enabled ? 'ACTIVO' : 'PAUSADO') + '</strong></span>' +
          '</label>' +
          '<button type="button" class="cmd-row__reset" data-command-reset="' + esc(cmd.name) + '">RESTABLECER</button>' +
        '</div>' +
      '</article>';
    }).join('');
  }

  function updateCommandRow(name) {
    var row = $('[data-command-row="' + name + '"]');
    if (!row || !config) return;
    ensureCommandsConfig();
    var enabled = config.commands.disabled.indexOf(name) === -1;
    row.classList.toggle('is-disabled', !enabled);
    var toggle = $('[data-command-toggle="' + name + '"]', row);
    if (toggle) toggle.checked = enabled;
    var state = $('[data-command-state]', row);
    if (state) state.textContent = enabled ? 'ACTIVO' : 'PAUSADO';
    var input = $('[data-command-about="' + name + '"]', row);
    var custom = config.commands.about[name] || '';
    if (input) input.value = custom;
    var small = $('.cmd-row__about small', row);
    if (small) {
      var usage = small.textContent.split(' · ')[0];
      small.textContent = usage + (custom ? ' · descripción personalizada' : ' · descripción por defecto');
    }
    var commands = allCommands || [];
    var disabledCount = commands.filter(function (cmd) { return config.commands.disabled.indexOf(cmd.name) !== -1; }).length;
    var stats = $('#cmd-stats');
    if (stats) stats.textContent = (commands.length - disabledCount) + ' activos · ' + disabledCount + ' desactivados · ' + commands.length + ' en total';
  }

  function setCommandEnabled(name, enabled) {
    ensureCommandsConfig();
    var set = config.commands.disabled.filter(function (item) { return item !== name; });
    if (!enabled) set.push(name);
    config.commands.disabled = set;
    updateCommandRow(name);
    markDirty();
  }

  function setCommandAbout(name, value) {
    ensureCommandsConfig();
    var text = String(value || '').trim();
    if (text) config.commands.about[name] = text;
    else delete config.commands.about[name];
    var row = $('[data-command-row="' + name + '"]');
    if (row) {
      var input = $('[data-command-about="' + name + '"]', row);
      var small = $('.cmd-row__about small', row);
      if (small) {
        var usage = small.textContent.split(' · ')[0];
        small.textContent = usage + (text ? ' · descripción personalizada' : ' · descripción por defecto');
      }
      if (input && input.value !== String(value || '')) input.value = value || '';
    }
    markDirty();
  }

  function resetCommand(name) {
    ensureCommandsConfig();
    delete config.commands.about[name];
    config.commands.disabled = config.commands.disabled.filter(function (item) { return item !== name; });
    var row = $('[data-command-row="' + name + '"]');
    if (row) {
      var input = $('[data-command-about="' + name + '"]', row);
      if (input) input.value = '';
    }
    updateCommandRow(name);
    markDirty();
  }

  async function syncCommands() {
    if (dirty) {
      var saved = await saveConfig();
      if (!saved) return;
    }
    setBusy('#commands-sync-btn', true);
    setBusy('#overview-sync-btn', true);
    try {
      var data = await api('/api/admin/commands/sync', { method: 'POST' });
      toast('Comandos sincronizados con Matador (' + data.count + ')', 'ok');
      await refreshOverview();
    } catch (err) {
      if (err.status !== 401) toast(err.message || 'No se pudo sincronizar con Matador.', 'error');
    } finally {
      setBusy('#commands-sync-btn', false);
      setBusy('#overview-sync-btn', false);
    }
  }

  /* ---------- Overview & audit ---------- */

  function renderOverview() {
    if (!overview) return;
    var s = overview.stats || {};
    var bot = overview.bot || {};
    var auth = overview.auth || {};
    var cards = [
      { value: formatNumber(s.servers || 0), label: 'SERVIDORES', note: 'visibles por el bot', cls: ' stat-card--accent' },
      { value: formatNumber(s.unique_members || 0), label: 'MIEMBROS ÚNICOS', note: 'en esos servidores', cls: '' },
      { value: formatNumber(s.commands_run || 0), label: 'COMANDOS EJECUTADOS', note: 'desde el arranque', cls: '' },
      { value: formatNumber(s.interactions || 0), label: 'INTERACCIONES', note: 'atendidas en vivo', cls: '' },
      { value: formatNumber(s.messages_sent || 0), label: 'MENSAJES ENVIADOS', note: 'respuestas y avisos', cls: '' },
      { value: (s.commands_available != null ? s.commands_available : '—') + ' / ' + (s.commands_total != null ? s.commands_total : '—'), label: 'COMANDOS ACTIVOS', note: 'disponibles ahora', cls: '' },
      { value: formatDuration(s.uptime_seconds || 0), label: 'TIEMPO EN LÍNEA', note: 'sin reinicios', cls: '' },
      { value: 'v' + (bot.version || s.version || '—'), label: 'VERSIÓN', note: 'All In One', cls: ' stat-card--dark' }
    ];
    $('#overview-stats').innerHTML = cards.map(function (card) {
      return '<article class="stat-card' + card.cls + '">' +
        '<span class="stat-card__value">' + esc(card.value) + '</span>' +
        '<span class="stat-card__label">' + esc(card.label) + '</span>' +
        '<span class="stat-card__note">' + esc(card.note) + '</span>' +
      '</article>';
    }).join('');

    var servers = overview.servers || [];
    $('#servers-count').textContent = servers.length + ' servidor' + (servers.length === 1 ? '' : 'es');
    var tbody = $('#servers-table tbody');
    if (tbody) {
      if (!servers.length) {
        tbody.innerHTML = '<tr><td colspan="4" class="empty-row">El bot todavía no ve ningún servidor.</td></tr>';
      } else {
        tbody.innerHTML = servers.map(function (server) {
          return '<tr><td>' + esc(server.name) + '<br><span class="mono-cell">' + esc(server.id) + '</span></td>' +
            '<td>' + formatNumber(server.members) + '</td><td>' + formatNumber(server.channels) + '</td><td>' + formatNumber(server.roles) + '</td></tr>';
        }).join('');
      }
    }

    var gateway = bot.gateway || {};
    var online = !!gateway.connected;
    var botInfo = $('#bot-info');
    if (botInfo) {
      var rows = [
        ['Nombre', '@' + esc(bot.handle || '—') + ' · ' + esc(bot.name || '—')],
        ['Bot ID', '<span class="mono-cell">' + esc(bot.id || '—') + '</span>'],
        ['App ID', '<span class="mono-cell">' + esc(bot.app_id || '—') + '</span>'],
        ['API', '<span class="mono-cell">' + esc(bot.base_url || '—') + '</span>'],
        ['Gateway', online ? '<span class="badge badge--ok">CONECTADO</span>' : '<span class="badge badge--warn">DESCONECTADO</span>'],
        ['Reconexiones', formatNumber(gateway.reconnects || 0)],
        ['Invitación', '<a href="' + esc(bot.invite_url || '#') + '" target="_blank" rel="noopener">Abrir enlace ↗</a>'],
        ['Soporte', '<a href="' + esc(bot.support_url || '#') + '" target="_blank" rel="noopener">Abrir enlace ↗</a>'],
        ['Web pública', '<a href="' + esc(bot.public_url || '/') + '" target="_blank" rel="noopener">' + esc(bot.public_url || '/') + ' ↗</a>'],
        ['Sesiones activas', formatNumber(auth.sessions_active || 0)]
      ];
      botInfo.innerHTML = rows.map(function (row) {
        return '<dt>' + row[0] + '</dt><dd>' + row[1] + '</dd>';
      }).join('');
    }
    $('#bot-version').textContent = 'v' + (bot.version || '—');

    var top = s.top_commands || [];
    var topWrap = $('#top-commands-admin');
    if (topWrap) {
      if (!top.length) {
        topWrap.innerHTML = '<div class="editor-empty">Todavía no hay comandos registrados en el contador.</div>';
      } else {
        var max = Math.max.apply(null, top.map(function (item) { return Number(item.count) || 0; })) || 1;
        topWrap.innerHTML = top.map(function (item, i) {
          var width = Math.max(4, Math.round(((Number(item.count) || 0) / max) * 100));
          return '<div class="top-row">' +
            '<span class="top-row__rank">' + pad(i + 1) + '</span>' +
            '<div class="top-row__name"><strong>/' + esc(item.command) + '</strong><div class="top-row__bar"><span style="width:' + width + '%"></span></div></div>' +
            '<span class="top-row__count">' + formatNumber(item.count) + '</span>' +
          '</div>';
        }).join('');
      }
    }

    var recent = overview.audit || [];
    var recentWrap = $('#recent-audit');
    if (recentWrap) {
      if (!recent.length) {
        recentWrap.innerHTML = '<div class="editor-empty">Sin actividad registrada todavía.</div>';
      } else {
        recentWrap.innerHTML = recent.slice(0, 6).map(function (entry) {
          return '<div class="audit-mini__row"><strong>' + esc(entry.action) + '</strong><time>' + esc(formatTime(entry.created_at)) + '</time><small>' + esc(entry.detail) + ' · ' + esc(entry.actor) + '</small></div>';
        }).join('');
      }
    }

    var dot = $('#sidebar-dot');
    if (dot) dot.classList.toggle('is-online', online);
    var botName = $('#sidebar-bot-name');
    if (botName) botName.textContent = bot.handle ? ('@' + bot.handle.toUpperCase()) : 'ALL IN ONE';
    var botStatus = $('#sidebar-bot-status');
    if (botStatus) botStatus.textContent = online ? ('Conectado · ' + (s.servers || 0) + ' servidor' + ((s.servers || 0) === 1 ? '' : 'es')) : 'Desconectado del gateway';
  }

  function renderAudit() {
    var tbody = $('#audit-list');
    if (!tbody) return;
    if (!auditEntries.length) {
      tbody.innerHTML = '<tr><td colspan="4" class="empty-row">Sin eventos de auditoría.</td></tr>';
      return;
    }
    tbody.innerHTML = auditEntries.map(function (entry) {
      var cls = 'badge';
      if (entry.action === 'config_update' || entry.action === 'commands_sync' || entry.action === 'setup') cls += ' badge--gold';
      if (entry.action === 'login_failed') cls += ' badge--warn';
      return '<tr>' +
        '<td class="mono-cell">' + esc(formatTime(entry.created_at)) + '</td>' +
        '<td>' + esc(entry.actor) + '</td>' +
        '<td><span class="' + cls + '">' + esc(entry.action) + '</span></td>' +
        '<td>' + esc(entry.detail) + '</td>' +
      '</tr>';
    }).join('');
  }

  function renderSecurityInfo() {
    var wrap = $('#security-info');
    if (!wrap || !overview) return;
    var auth = overview.auth || {};
    var bot = overview.bot || {};
    var modeLabel = auth.password_mode === 'stored'
      ? 'Contraseña guardada en la base de datos (hash + sal)'
      : auth.password_mode === 'env'
        ? 'Variable de entorno DASHBOARD_PASSWORD'
        : 'Sin configurar';
    var rows = [
      ['Modo de acceso', esc(modeLabel)],
      ['Sesiones activas', formatNumber(auth.sessions_active || 0)],
      ['Duración de sesión', formatDuration(auth.session_ttl_seconds || 0)],
      ['Versión', 'v' + esc(bot.version || '—')],
      ['Web pública', esc(bot.public_url || '—')],
      ['Puerto', '28571']
    ];
    wrap.innerHTML = rows.map(function (row) { return '<dt>' + row[0] + '</dt><dd>' + row[1] + '</dd>'; }).join('');
  }

  function renderSupportLinks() {
    if (!overview) return;
    var bot = overview.bot || {};
    var support = $('#support-url-readonly');
    if (support) support.textContent = bot.support_url || '—';
    var invite = $('#invite-url-readonly');
    if (invite) invite.textContent = bot.invite_url || '—';
  }

  /* ---------- Resets ---------- */

  async function resetSection(section) {
    if (!config) return;
    if (!window.confirm('¿Restablecer esta sección a los valores por defecto? Los cambios se aplicarán al guardar.')) return;
    try {
      if (!defaults) defaults = await api('/api/admin/defaults');
      if (!(section in defaults)) return;
      config[section] = clone(defaults[section]);
      markDirty();
      bindInputs();
      renderEditors();
      renderCommandsList();
      renderAppearancePreview();
      renderSupportLinks();
      toast('Sección restablecida. Recuerda guardar los cambios.', 'ok');
    } catch (err) {
      if (err.status !== 401) toast(err.message || 'No se pudieron cargar los valores por defecto.', 'error');
    }
  }

  /* ---------- Password ---------- */

  async function handlePasswordSubmit(event) {
    event.preventDefault();
    var current = $('#pw-current').value;
    var next = $('#pw-new').value;
    var confirm = $('#pw-confirm').value;
    var errorEl = $('#pw-error');
    function fail(message) { errorEl.textContent = message; errorEl.hidden = false; }
    errorEl.hidden = true;
    if (!current || !next) { fail('Completa todos los campos.'); return; }
    if (next.length < 8) { fail('La nueva contraseña debe tener al menos 8 caracteres.'); return; }
    if (next !== confirm) { fail('Las nuevas contraseñas no coinciden.'); return; }
    setBusy('#pw-submit', true);
    try {
      await api('/api/admin/password', { method: 'POST', body: JSON.stringify({ current_password: current, new_password: next }) });
      $('#password-form').reset();
      toast('Contraseña actualizada. Las demás sesiones se han cerrado.', 'ok');
      await refreshOverview();
    } catch (err) {
      if (err.status !== 401) fail(err.message || 'No se pudo actualizar la contraseña.');
    } finally {
      setBusy('#pw-submit', false);
    }
  }

  /* ---------- Events ---------- */

  function bindEvents() {
    var authForm = $('#auth-form');
    if (authForm) authForm.addEventListener('submit', handleAuthSubmit);
    var toggle = $('#toggle-password');
    if (toggle) {
      toggle.addEventListener('click', function () {
        var input = $('#auth-password');
        var show = input.type === 'password';
        input.type = show ? 'text' : 'password';
        toggle.textContent = show ? 'OCULTAR' : 'VER';
        toggle.setAttribute('aria-label', show ? 'Ocultar contraseña' : 'Mostrar contraseña');
      });
    }

    $$('.nav-item').forEach(function (btn) {
      btn.addEventListener('click', function () { switchView(btn.getAttribute('data-view-btn')); });
    });
    document.addEventListener('click', function (event) {
      var goto = event.target.closest('[data-goto]');
      if (goto) { switchView(goto.getAttribute('data-goto')); return; }
      var addBtn = event.target.closest('[data-editor-add]');
      if (addBtn && config) {
        var editorName = addBtn.getAttribute('data-editor-add');
        var def = EDITORS[editorName];
        if (!def) return;
        if (!Array.isArray(config.content[editorName])) config.content[editorName] = [];
        config.content[editorName].push(def.create());
        renderEditor(editorName);
        markDirty();
        return;
      }
      var removeBtn = event.target.closest('[data-editor-remove]');
      if (removeBtn && config) {
        var removeName = removeBtn.getAttribute('data-editor-remove');
        var index = Number(removeBtn.getAttribute('data-index'));
        if (Array.isArray(config.content[removeName]) && isFinite(index)) {
          config.content[removeName].splice(index, 1);
          renderEditor(removeName);
          markDirty();
        }
        return;
      }
      var resetBtn = event.target.closest('[data-reset-section]');
      if (resetBtn) { resetSection(resetBtn.getAttribute('data-reset-section')); return; }
      var cmdReset = event.target.closest('[data-command-reset]');
      if (cmdReset && config) {
        resetCommand(cmdReset.getAttribute('data-command-reset'));
        return;
      }
    });

    document.addEventListener('input', function (event) {
      var el = event.target;
      if (!el || !el.matches) return;
      if (el.matches('[data-bind], [data-bind-list], [data-color-picker]')) {
        updateBoundInput(el);
        return;
      }
      if (el.matches('[data-command-about]')) {
        setCommandAbout(el.getAttribute('data-command-about'), el.value);
        return;
      }
      if (el.id === 'cmd-search') {
        cmdSearch = el.value || '';
        renderCommandsList();
      }
    });
    document.addEventListener('change', function (event) {
      var el = event.target;
      if (!el || !el.matches) return;
      if (el.matches('[data-command-toggle]')) {
        setCommandEnabled(el.getAttribute('data-command-toggle'), el.checked);
        return;
      }
      if (el.matches('[data-bind], [data-bind-list], [data-color-picker]') && (el.type === 'checkbox' || el.type === 'color' || el.tagName === 'SELECT')) {
        updateBoundInput(el);
      }
    });

    var sidebarOpen = $('#sidebar-open');
    if (sidebarOpen) sidebarOpen.addEventListener('click', openSidebar);
    var sidebarClose = $('#sidebar-close');
    if (sidebarClose) sidebarClose.addEventListener('click', closeSidebar);
    var scrim = $('#sidebar-scrim');
    if (scrim) scrim.addEventListener('click', closeSidebar);

    var saveBtn = $('#save-btn');
    if (saveBtn) saveBtn.addEventListener('click', saveConfig);
    var refreshBtn = $('#refresh-btn');
    if (refreshBtn) refreshBtn.addEventListener('click', refreshAll);
    var logoutBtn = $('#logout-btn');
    if (logoutBtn) logoutBtn.addEventListener('click', logout);
    var securityLogout = $('#security-logout');
    if (securityLogout) securityLogout.addEventListener('click', logout);

    var overviewSync = $('#overview-sync-btn');
    if (overviewSync) overviewSync.addEventListener('click', syncCommands);
    var overviewInvite = $('#overview-copy-invite');
    if (overviewInvite) {
      overviewInvite.addEventListener('click', function () {
        var url = overview && overview.bot && overview.bot.invite_url;
        if (url) copyText(url, 'invitación del bot');
      });
    }

    var cmdSync = $('#commands-sync-btn');
    if (cmdSync) cmdSync.addEventListener('click', syncCommands);
    var enableAll = $('#enable-all-commands');
    if (enableAll) {
      enableAll.addEventListener('click', function () {
        if (!config) return;
        ensureCommandsConfig();
        config.commands.disabled = [];
        renderCommandsList();
        markDirty();
      });
    }
    var disableAll = $('#disable-all-commands');
    if (disableAll) {
      disableAll.addEventListener('click', function () {
        if (!config) return;
        if (!window.confirm('¿Desactivar todos los comandos? Podrás reactivarlos antes de guardar.')) return;
        ensureCommandsConfig();
        config.commands.disabled = (allCommands || []).map(function (cmd) { return cmd.name; });
        renderCommandsList();
        markDirty();
      });
    }

    var copySupport = $('#copy-support-url');
    if (copySupport) {
      copySupport.addEventListener('click', function () {
        var text = $('#support-url-readonly').textContent;
        if (text && text !== '—') copyText(text, 'URL de soporte');
      });
    }
    var copyInvite = $('#copy-invite-url');
    if (copyInvite) {
      copyInvite.addEventListener('click', function () {
        var text = $('#invite-url-readonly').textContent;
        if (text && text !== '—') copyText(text, 'invitación del bot');
      });
    }

    var auditRefresh = $('#audit-refresh');
    if (auditRefresh) auditRefresh.addEventListener('click', refreshAudit);

    var passwordForm = $('#password-form');
    if (passwordForm) passwordForm.addEventListener('submit', handlePasswordSubmit);

    document.addEventListener('keydown', function (event) {
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 's') {
        if ($('#app') && !$('#app').hidden) {
          event.preventDefault();
          if (dirty) saveConfig();
        }
      }
      if (event.key === 'Escape') closeSidebar();
    });

    window.addEventListener('beforeunload', function (event) {
      if (dirty) {
        event.preventDefault();
        event.returnValue = '';
      }
    });

    window.addEventListener('hashchange', function () {
      if (!$('#app') || $('#app').hidden) return;
      var hash = (window.location.hash || '').replace('#', '');
      if (VIEW_META[hash] && hash !== activeView) switchView(hash, true);
    });
  }

  /* ---------- Boot ---------- */

  function boot() {
    bindEvents();
    checkAuthStatus();
  }

  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', boot);
  else boot();
})();
