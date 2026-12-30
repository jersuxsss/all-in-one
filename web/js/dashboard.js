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
  var authStatus = null;
  var role = 'viewer';
  var matador = null;
  var serversData = null;
  var userConfig = null;
  var userConfigServerId = '';
  var userConfigSearch = '';
  var userConfigDirty = false;
  var userConfigSaving = false;

  var VIEW_META = {
    overview: { title: 'Overview', crumb: 'OVERVIEW' },
    servers: { title: 'Servers', crumb: 'MATADOR SERVERS' },
    configure: { title: 'Configure', crumb: 'SERVER CONFIGURATION' },
    site: { title: 'Site', crumb: 'PUBLIC SITE' },
    commands: { title: 'Commands', crumb: 'COMMANDS' },
    support: { title: 'Support & tickets', crumb: 'SUPPORT & TICKETS' },
    content: { title: 'Content', crumb: 'EDITORIAL CONTENT' },
    appearance: { title: 'Appearance', crumb: 'APPEARANCE' },
    security: { title: 'Security', crumb: 'SECURITY' },
    audit: { title: 'Audit', crumb: 'AUDIT' }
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
    try { return new Intl.NumberFormat('en-US').format(num); }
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
      return new Date(ts * 1000).toLocaleString('en-US', { day: '2-digit', month: 'short', hour: '2-digit', minute: '2-digit' });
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
    function done() { toast('Copied: ' + (label || value), 'ok'); }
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
        if (ok) done(); else toast('Manual copy: ' + value, 'error');
      } catch (err) { toast('Manual copy: ' + value, 'error'); }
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
      response = await fetch(path, { method: options.method || 'GET', headers: headers, body: options.body, credentials: 'same-origin' });
    } catch (err) {
      throw new Error('Could not reach the server.');
    }
    var text = await response.text();
    var data = null;
    if (text) { try { data = JSON.parse(text); } catch (err) { data = null; } }
    if (response.status === 401 && path !== '/api/auth/login' && path !== '/api/auth/setup' && path !== '/api/auth/status') {
      clearToken();
      showAuthScreen({ setup_required: false, matador_oauth: authStatus ? authStatus.matador_oauth : true });
      throw new Error((data && data.error) || 'Your session expired. Sign in again.');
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
    authStatus = status;
    setupRequired = !!status.setup_required;
    var screen = $('#auth-screen');
    var app = $('#app');
    if (screen) screen.hidden = false;
    if (app) app.hidden = true;
    var oauthOn = status.matador_oauth !== false;
    var matadorBtn = $('#matador-login-btn');
    if (matadorBtn) matadorBtn.hidden = !oauthOn;
    var matadorNote = $('#matador-login-note');
    if (matadorNote) {
      matadorNote.hidden = !oauthOn;
      matadorNote.textContent = oauthOn ? 'OAuth 2.0 + PKCE · scopes: identify + servers' : 'Matador OAuth is not configured on this server';
    }
    var divider = $('#auth-divider');
    if (divider) divider.hidden = !oauthOn;
    $('#auth-mode').textContent = setupRequired ? 'FIRST RUN · SETUP' : 'PRIVATE ACCESS · SECURE SESSION';
    $('#auth-title').textContent = setupRequired ? 'Create the deck key.' : 'Sign in to Command Deck';
    $('#auth-sub').textContent = setupRequired
      ? 'Continue with Matador to manage the deck, or create an admin password as a fallback.'
      : 'Continue with Matador to see the bot servers, manage your own servers and configure All In One, or use the owner password.';
    $('#field-confirm').hidden = !setupRequired;
    $('#auth-password').setAttribute('autocomplete', setupRequired ? 'new-password' : 'current-password');
    $('#auth-submit').querySelector('span').textContent = setupRequired ? 'CREATE PASSWORD & SIGN IN' : 'SIGN IN';
    $('#auth-note').textContent = setupRequired
      ? 'At least 8 characters · stored as a salted hash in the database.'
      : 'Private session · the password is never stored in plain text.';
    setAuthError('');
    $('#auth-password').value = '';
    $('#auth-confirm').value = '';
    setAuthBusy(false);
  }

  function consumeAuthQuery() {
    var params = new URLSearchParams(window.location.search || '');
    var authError = params.get('auth_error');
    var authOk = params.get('auth') === 'matador';
    if (authError || authOk) {
      try { history.replaceState(null, '', window.location.pathname + (window.location.hash || '')); } catch (err) { /* ignore */ }
    }
    return { error: authError, ok: authOk };
  }

  async function checkAuthStatus() {
    var query = consumeAuthQuery();
    if (query.ok) clearToken();
    try {
      var headers = {};
      if (token) headers.Authorization = 'Bearer ' + token;
      var response = await fetch('/api/auth/status', { headers: headers, credentials: 'same-origin' });
      var data = await response.json();
      if (data.authenticated) {
        authStatus = data;
        role = data.role || 'admin';
        matador = data.matador || null;
        showApp();
        await loadAll();
        if (query.ok) toast('Signed in with Matador.', 'ok');
      } else {
        if (token) clearToken();
        role = 'viewer';
        matador = null;
        showAuthScreen(data);
        if (query.error) setAuthError(query.error);
      }
    } catch (err) {
      showAuthScreen({ setup_required: false });
      setAuthError('Could not reach the server.');
    }
  }

  async function handleAuthSubmit(event) {
    event.preventDefault();
    var password = $('#auth-password').value;
    var confirm = $('#auth-confirm').value;
    setAuthError('');
    if (!password) { setAuthError('Enter the password.'); return; }
    if (setupRequired) {
      if (password.length < 8) { setAuthError('Password must be at least 8 characters.'); return; }
      if (password !== confirm) { setAuthError('Passwords do not match.'); return; }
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
        setAuthError(data.error || 'Could not sign in.');
        setAuthBusy(false);
        return;
      }
      token = data.token;
      try { localStorage.setItem(TOKEN_KEY, token); } catch (err) { /* ignore */ }
      $('#auth-password').value = '';
      $('#auth-confirm').value = '';
      setAuthBusy(false);
      role = 'admin';
      matador = null;
      authStatus = Object.assign({}, authStatus || {}, { authenticated: true, role: 'admin', matador: null });
      showApp();
      await loadAll();
    } catch (err) {
      setAuthError('Could not reach the server.');
      setAuthBusy(false);
    }
  }

  async function logout() {
    if (dirty && !window.confirm('You have unsaved changes. Sign out anyway?')) return;
    var oauthOn = authStatus ? authStatus.matador_oauth : true;
    try {
      var headers = {};
      if (token) headers.Authorization = 'Bearer ' + token;
      await fetch('/api/auth/logout', { method: 'POST', headers: headers });
    } catch (err) { /* ignore */ }
    clearToken();
    dirty = false;
    config = null;
    overview = null;
    serversData = null;
    authStatus = null;
    role = 'viewer';
    matador = null;
    userConfig = null;
    userConfigServerId = '';
    userConfigSearch = '';
    userConfigDirty = false;
    userConfigSaving = false;
    showAuthScreen({ setup_required: false, matador_oauth: oauthOn });
    checkAuthStatus();
  }

  /* ---------- App shell ---------- */

  var ADMIN_VIEWS = ['site', 'commands', 'support', 'content', 'appearance', 'security', 'audit'];

  function avatarMarkup(avatar, name) {
    var label = String(name || 'M').trim().charAt(0).toUpperCase() || 'M';
    var url = String(avatar || '').trim();
    if (/^https?:\/\//i.test(url)) {
      return '<span class="avatar avatar--image" style="background-image:url(\'' + esc(url).replace(/'/g, '%27') + '\')" aria-hidden="true">' + esc(label) + '</span>';
    }
    return '<span class="avatar" aria-hidden="true">' + esc(label) + '</span>';
  }

  function setAvatar(el, avatar, name) {
    if (!el) return;
    var label = String(name || 'M').trim().charAt(0).toUpperCase() || 'M';
    el.textContent = label;
    var url = String(avatar || '').trim();
    if (/^https?:\/\//i.test(url)) {
      el.classList.add('avatar--image');
      el.style.backgroundImage = 'url("' + url.replace(/"/g, '%22') + '")';
    } else {
      el.classList.remove('avatar--image');
      el.style.backgroundImage = '';
    }
  }

  function applyRoleUI() {
    var isAdmin = role === 'admin';
    $$('[data-admin-only]').forEach(function (el) { el.hidden = !isAdmin; });
    $$('[data-user-only]').forEach(function (el) { el.hidden = isAdmin; });
    var saveBtn = $('#save-btn');
    if (saveBtn) saveBtn.hidden = !isAdmin || activeView === 'configure';
    var dirtyPill = $('#dirty-pill');
    if (dirtyPill && !isAdmin) dirtyPill.hidden = true;

    var heroKicker = $('#overview-hero-kicker');
    var heroTitle = $('#overview-hero-title');
    var heroDesc = $('#overview-hero-desc');
    if (heroKicker) heroKicker.textContent = isAdmin ? 'LIVE OVERVIEW' : 'YOUR DECK';
    if (heroTitle) {
      heroTitle.innerHTML = isAdmin
        ? 'Everything under control. <em>And in sight.</em>'
        : 'Your servers. <em>Your bot.</em>';
    }
    if (heroDesc) {
      heroDesc.textContent = isAdmin
        ? 'Bot status, the website and the living archive in real time. Data refreshes when you press Refresh or after saving.'
        : 'See where All In One lives, invite it to your servers and tune how it behaves in the servers you manage.';
    }

    var userWrap = $('#sidebar-user');
    if (userWrap) {
      userWrap.hidden = !matador && !isAdmin;
      if (matador) {
        setAvatar($('#sidebar-avatar'), matador.avatar, matador.name || matador.username);
        $('#sidebar-user-name').textContent = matador.name || matador.username || 'Matador user';
        $('#sidebar-user-role').textContent = (matador.username ? '@' + matador.username + ' · ' : '') + (isAdmin ? 'Owner' : 'User');
      } else if (isAdmin) {
        setAvatar($('#sidebar-avatar'), '', 'A');
        $('#sidebar-user-name').textContent = 'Owner password';
        $('#sidebar-user-role').textContent = 'Owner';
      }
    }

    var welcome = $('#welcome-strip');
    if (welcome) {
      welcome.hidden = !matador && !isAdmin;
      if (matador) {
        setAvatar($('#welcome-avatar'), matador.avatar, matador.name || matador.username);
        $('#welcome-name').textContent = (matador.name || matador.username || 'Matador user') + (matador.username ? ' · @' + matador.username : '');
        $('#welcome-role').textContent = isAdmin ? 'Owner · Matador sign-in' : 'User · Matador sign-in';
        var reconnect = $('#welcome-reconnect');
        if (reconnect) reconnect.hidden = true;
      } else if (isAdmin) {
        setAvatar($('#welcome-avatar'), '', 'A');
        $('#welcome-name').textContent = 'Owner password session';
        $('#welcome-role').textContent = 'Owner';
        var reconnectPw = $('#welcome-reconnect');
        if (reconnectPw) reconnectPw.hidden = false;
      }
    }
  }

  function showApp() {
    $('#auth-screen').hidden = true;
    $('#app').hidden = false;
    applyRoleUI();
    closeSidebar();
    var hash = (window.location.hash || '').replace('#', '');
    if (VIEW_META[hash]) activeView = hash;
    switchView(activeView, true);
  }

  function switchView(view, silent) {
    if (!VIEW_META[view]) view = 'overview';
    if (role !== 'admin' && ADMIN_VIEWS.indexOf(view) !== -1) view = 'overview';
    activeView = view;
    $$('.view').forEach(function (section) {
      section.classList.toggle('is-active', section.getAttribute('data-view') === view);
    });
    $$('.nav-item').forEach(function (btn) {
      btn.classList.toggle('is-active', btn.getAttribute('data-view-btn') === view);
    });
    var viewTitle = view === 'configure' && role === 'admin' ? 'Server setup' : VIEW_META[view].title;
    $('#page-title').textContent = viewTitle;
    $('#crumb').textContent = VIEW_META[view].crumb;
    document.title = viewTitle + ' — All In One Command Deck';
    if (!silent) {
      try { history.replaceState(null, '', '#' + view); } catch (err) { /* ignore */ }
    }
    closeSidebar();
    window.scrollTo(0, 0);
    if (view === 'configure') initUserConfigView();
    var adminSave = $('#save-btn');
    if (adminSave && role === 'admin') adminSave.hidden = view === 'configure';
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
      var isAdmin = role === 'admin';
      var requests = [api('/api/admin/overview'), api('/api/matador/servers')];
      if (isAdmin) requests.push(api('/api/admin/config'), api('/api/admin/audit'));
      var results = await Promise.all(requests);
      overview = results[0];
      serversData = results[1];
      if (isAdmin) {
        config = results[2];
        auditEntries = (results[3] && results[3].entries) || [];
      } else {
        config = null;
        auditEntries = [];
      }
      allCommands = (overview && overview.commands) || [];
      if (overview && overview.auth) {
        if (overview.auth.role) role = overview.auth.role;
        if (overview.auth.matador) matador = overview.auth.matador;
      }
      dirty = false;
      updateDirtyUI();
      applyRoleUI();
      if (config) {
        bindInputs();
        renderEditors();
        renderCommandsList();
        renderAppearancePreview();
        renderSupportLinks();
      }
      renderOverview();
      renderServers();
      renderAudit();
      renderSecurityInfo();
      switchView(activeView, true);
    } catch (err) {
      if (err.status !== 401) toast(err.message || 'Could not load data.', 'error');
    } finally {
      setBusy('#refresh-btn', false);
    }
  }

  async function loadServers() {
    try {
      serversData = await api('/api/matador/servers');
      if (serversData && serversData.matador) matador = serversData.matador;
      if (serversData && serversData.role) role = serversData.role;
      renderServers();
      applyRoleUI();
      if (activeView === 'configure') initUserConfigView();
    } catch (err) {
      if (err.status !== 401) toast(err.message || 'Could not load servers.', 'error');
    }
  }

  async function refreshOverview() {
    try {
      var isAdmin = role === 'admin';
      var requests = [api('/api/admin/overview'), api('/api/matador/servers')];
      if (isAdmin) requests.push(api('/api/admin/audit'));
      var results = await Promise.all(requests);
      overview = results[0];
      serversData = results[1];
      auditEntries = isAdmin ? ((results[2] && results[2].entries) || []) : [];
      allCommands = (overview && overview.commands) || [];
      renderOverview();
      renderServers();
      renderAudit();
      renderSecurityInfo();
      renderSupportLinks();
      if (config) renderCommandsList();
    } catch (err) {
      if (err.status !== 401) console.warn(err);
    }
  }

  async function refreshAudit() {
    if (role !== 'admin') return;
    try {
      var data = await api('/api/admin/audit');
      auditEntries = (data && data.entries) || [];
      renderAudit();
    } catch (err) {
      if (err.status !== 401) toast(err.message || 'Could not load the audit log.', 'error');
    }
  }

  async function saveConfig() {
    if (!config || saving || role !== 'admin') return false;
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
          toast('Changes saved · ' + data.commands_sync.count + ' commands synced with Matador', 'ok');
        } else {
          toast('Changes saved, but sync failed: ' + (data.commands_sync.error || 'unknown error'), 'error');
        }
      } else {
        toast('Changes saved. The site is already showing them.', 'ok');
      }
      await refreshOverview();
      return true;
    } catch (err) {
      if (err.status !== 401) toast(err.message || 'Could not save configuration.', 'error');
      return false;
    } finally {
      saving = false;
      updateDirtyUI();
    }
  }

  async function refreshAll() {
    if (dirty && !window.confirm('You have unsaved changes. Discard them and reload?')) return;
    await loadAll();
    toast('Data refreshed.', 'ok');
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
      title: 'Stat',
      empty: 'No stat cards. The stats section will be hidden.',
      create: function () { return { key: 'commands_available', label: 'NEW STAT', note: '' }; },
      render: function (item, i) {
        var options = STAT_KEYS.map(function (key) {
          return '<option value="' + esc(key) + '"' + (item.key === key ? ' selected' : '') + '>' + esc(key) + '</option>';
        }).join('');
        return '<div class="d-grid">' +
          '<label class="field"><span>DATA KEY</span><select data-bind="content.stats.' + i + '.key">' + options + '</select></label>' +
          '<label class="field"><span>LABEL</span><input type="text" data-bind="content.stats.' + i + '.label" value="' + esc(item.label) + '" maxlength="60"></label>' +
          '<label class="field field--full"><span>NOTE</span><input type="text" data-bind="content.stats.' + i + '.note" value="' + esc(item.note) + '" maxlength="120"></label>' +
        '</div>';
      }
    },
    features: {
      title: 'Feature',
      empty: 'No feature cards.',
      create: function () { return { tag: 'NEW · SECTION', title: 'New feature', text: '' }; },
      render: function (item, i) {
        return '<div class="d-grid">' +
          '<label class="field"><span>LABEL</span><input type="text" data-bind="content.features.' + i + '.tag" value="' + esc(item.tag) + '" maxlength="60"></label>' +
          '<label class="field"><span>TITLE</span><input type="text" data-bind="content.features.' + i + '.title" value="' + esc(item.title) + '" maxlength="120"></label>' +
          '<label class="field field--full"><span>TEXT</span><textarea data-bind="content.features.' + i + '.text" rows="2" maxlength="600">' + esc(item.text) + '</textarea></label>' +
        '</div>';
      }
    },
    steps: {
      title: 'Step',
      empty: 'No support steps.',
      create: function () { return { title: 'New step', text: '' }; },
      render: function (item, i) {
        return '<div class="d-grid">' +
          '<label class="field"><span>TITLE</span><input type="text" data-bind="content.support_steps.' + i + '.title" value="' + esc(item.title) + '" maxlength="120"></label>' +
          '<label class="field field--full"><span>TEXT</span><textarea data-bind="content.support_steps.' + i + '.text" rows="2" maxlength="600">' + esc(item.text) + '</textarea></label>' +
        '</div>';
      }
    },
    faq: {
      title: 'Question',
      empty: 'No FAQ items.',
      create: function () { return { question: 'New question', answer: 'New answer' }; },
      render: function (item, i) {
        return '<div class="d-grid">' +
          '<label class="field field--full"><span>QUESTION</span><input type="text" data-bind="content.faq.' + i + '.question" value="' + esc(item.question) + '" maxlength="240"></label>' +
          '<label class="field field--full"><span>ANSWER</span><textarea data-bind="content.faq.' + i + '.answer" rows="3" maxlength="1200">' + esc(item.answer) + '</textarea></label>' +
        '</div>';
      }
    },
    changelog: {
      title: 'Release',
      empty: 'No releases in the changelog.',
      create: function () { return { version: 'v0.0.0', date: new Date().toISOString().slice(0, 10), title: 'New release', items: [] }; },
      render: function (item, i) {
        return '<div class="d-grid">' +
          '<label class="field"><span>VERSION</span><input type="text" data-bind="content.changelog.' + i + '.version" value="' + esc(item.version) + '" maxlength="40"></label>' +
          '<label class="field"><span>DATE</span><input type="text" data-bind="content.changelog.' + i + '.date" value="' + esc(item.date) + '" maxlength="40"></label>' +
          '<label class="field field--full"><span>TITLE</span><input type="text" data-bind="content.changelog.' + i + '.title" value="' + esc(item.title) + '" maxlength="160"></label>' +
          '<label class="field field--full"><span>CHANGES (ONE PER LINE)</span><textarea data-bind-list="content.changelog.' + i + '.items" rows="3">' + esc((item.items || []).join('\n')) + '</textarea></label>' +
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
        '<button type="button" class="editor-item__remove" data-editor-remove="' + esc(name) + '" data-index="' + i + '">REMOVE ✕</button></div>' +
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
    if (stats) stats.textContent = (commands.length - disabledCount) + ' active · ' + disabledCount + ' disabled · ' + commands.length + ' total';
    if (!list.length) {
      wrap.innerHTML = '<div class="cmd-empty">NO COMMANDS MATCH YOUR SEARCH.</div>';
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
          '<input type="text" data-command-about="' + esc(cmd.name) + '" value="' + esc(custom) + '" placeholder="' + esc(fallback) + '" maxlength="300" aria-label="Description for /' + esc(cmd.name) + '">' +
          '<small>' + esc(cmd.usage || ('/' + cmd.name)) + (custom ? ' · custom description' : ' · default description') + '</small>' +
        '</div>' +
        '<div class="cmd-row__side">' +
          '<label class="switch-row" title="Enable or disable command">' +
            '<input type="checkbox" data-command-toggle="' + esc(cmd.name) + '"' + (enabled ? ' checked' : '') + '>' +
            '<span class="switch"></span><span><strong data-command-state>' + (enabled ? 'ACTIVE' : 'PAUSED') + '</strong></span>' +
          '</label>' +
          '<button type="button" class="cmd-row__reset" data-command-reset="' + esc(cmd.name) + '">RESET</button>' +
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
    if (state) state.textContent = enabled ? 'ACTIVE' : 'PAUSED';
    var input = $('[data-command-about="' + name + '"]', row);
    var custom = config.commands.about[name] || '';
    if (input) input.value = custom;
    var small = $('.cmd-row__about small', row);
    if (small) {
      var usage = small.textContent.split(' · ')[0];
      small.textContent = usage + (custom ? ' · custom description' : ' · default description');
    }
    var commands = allCommands || [];
    var disabledCount = commands.filter(function (cmd) { return config.commands.disabled.indexOf(cmd.name) !== -1; }).length;
    var stats = $('#cmd-stats');
    if (stats) stats.textContent = (commands.length - disabledCount) + ' active · ' + disabledCount + ' disabled · ' + commands.length + ' total';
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
        small.textContent = usage + (text ? ' · custom description' : ' · default description');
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
      toast('Commands synced with Matador (' + data.count + ')', 'ok');
      await refreshOverview();
    } catch (err) {
      if (err.status !== 401) toast(err.message || 'Could not sync with Matador.', 'error');
    } finally {
      setBusy('#commands-sync-btn', false);
      setBusy('#overview-sync-btn', false);
    }
  }

  /* ---------- Per-server user configuration ---------- */

  function userManagedServers() {
    var data = serversData || {};
    var users = (data.user_servers || []).filter(function (server) { return server && server.is_admin; });
    if (role !== 'admin') return users;
    var seen = {};
    var rows = [];
    users.forEach(function (server) {
      if (seen[server.id]) return;
      seen[server.id] = true;
      rows.push(server);
    });
    (data.bot_servers || []).forEach(function (server) {
      if (!server || !server.id || seen[server.id]) return;
      seen[server.id] = true;
      rows.push({ id: server.id, name: server.name || server.id, bot_present: true, is_admin: true, owner: true });
    });
    return rows;
  }

  function normalizeUserSystems() {
    if (!userConfig) return;
    if (!userConfig.verification || typeof userConfig.verification !== 'object') userConfig.verification = {};
    if (!userConfig.welcome || typeof userConfig.welcome !== 'object') userConfig.welcome = {};
    if (!userConfig.tickets || typeof userConfig.tickets !== 'object') userConfig.tickets = {};
    if (!Array.isArray(userConfig.channels)) userConfig.channels = [];
    if (!Array.isArray(userConfig.roles)) userConfig.roles = [];
    var v = userConfig.verification;
    if (typeof v.enabled !== 'boolean') v.enabled = false;
    var level = parseInt(v.level, 10);
    v.level = (level >= 1 && level <= 3) ? level : 1;
    if (typeof v.role_id !== 'string') v.role_id = '';
    if (typeof v.channel_id !== 'string') v.channel_id = '';
    if (typeof v.message !== 'string') v.message = '';
    var w = userConfig.welcome;
    if (typeof w.enabled !== 'boolean') w.enabled = false;
    if (typeof w.channel_id !== 'string') w.channel_id = '';
    if (typeof w.message !== 'string') w.message = '';
    var t = userConfig.tickets;
    if (typeof t.enabled !== 'boolean') t.enabled = false;
    if (typeof t.staff_role_id !== 'string') t.staff_role_id = '';
    if (typeof t.prefix !== 'string') t.prefix = '';
    if (typeof t.welcome !== 'string') t.welcome = '';
    if (typeof t.closed_message !== 'string') t.closed_message = '';
  }

  function fillUserSelect(id, items, selectedId, emptyLabel) {
    var select = $('#' + id);
    if (!select) return;
    var list = Array.isArray(items) ? items : [];
    var html = '<option value="">' + esc(emptyLabel) + '</option>';
    var found = false;
    list.forEach(function (item) {
      if (!item || !item.id) return;
      if (item.id === selectedId) found = true;
      var label = item.name || item.id;
      if (item.kind) label += ' · ' + item.kind;
      html += '<option value="' + esc(item.id) + '">' + esc(label) + '</option>';
    });
    if (selectedId && !found) {
      html += '<option value="' + esc(selectedId) + '">' + esc(selectedId) + ' · saved id</option>';
    }
    select.innerHTML = html;
    select.value = selectedId || '';
  }

  function updateUserSystemsStatus() {
    var status = $('#user-systems-status');
    if (!status || !userConfig) return;
    var v = userConfig.verification || {};
    var w = userConfig.welcome || {};
    var t = userConfig.tickets || {};
    status.textContent = 'Verification L' + (v.level || 1) + ' ' + (v.enabled ? 'ON' : 'OFF') +
      ' · Welcome ' + (w.enabled ? 'ON' : 'OFF') +
      ' · Tickets ' + (t.enabled ? 'ON' : 'OFF');
  }

  function renderUserSystems() {
    if (!userConfig) {
      var status = $('#user-systems-status');
      if (status) status.textContent = '—';
      return;
    }
    normalizeUserSystems();
    var v = userConfig.verification;
    var w = userConfig.welcome;
    var t = userConfig.tickets;
    $$('[data-user-config-toggle]').forEach(function (el) {
      var key = el.getAttribute('data-user-config-toggle');
      el.checked = !!getPath(userConfig, key);
    });
    $$('[data-user-config-bind]').forEach(function (el) {
      var key = el.getAttribute('data-user-config-bind');
      var value = getPath(userConfig, key);
      el.value = value == null ? '' : String(value);
    });
    fillUserSelect('user-config-verification-role', userConfig.roles, v.role_id, 'No verified role selected');
    fillUserSelect('user-config-verification-channel', userConfig.channels, v.channel_id, 'Same channel as /verify');
    fillUserSelect('user-config-welcome-channel', userConfig.channels, w.channel_id, 'No welcome channel selected');
    fillUserSelect('user-config-ticket-role', userConfig.roles, t.staff_role_id, 'No staff role selected');
    updateUserSystemsStatus();
  }

  function setUserConfigValue(key, value) {
    if (!userConfig) return;
    setPath(userConfig, key, value);
    updateUserSystemsStatus();
    markUserConfigDirty();
  }

  function markUserConfigDirty() {
    userConfigDirty = true;
    var saveBtn = $('#user-config-save');
    if (saveBtn) saveBtn.disabled = userConfigSaving;
  }

  function updateUserConfigSaveUI() {
    var saveBtn = $('#user-config-save');
    if (saveBtn) saveBtn.disabled = !userConfigDirty || userConfigSaving;
  }

  async function initUserConfigView() {
    var empty = $('#user-config-empty');
    var body = $('#user-config-body');
    if (!empty || !body) return;
    var emptyText = $('#user-config-empty-text');
    var loginBtn = $('#user-config-login');
    var isAdmin = role === 'admin';
    var linked = isAdmin || !!(serversData && serversData.matador);
    var managed = userManagedServers();
    if (!linked) {
      empty.hidden = false;
      body.hidden = true;
      if (emptyText) emptyText.textContent = 'Sign in with Matador to see the servers you manage and configure All In One for them.';
      if (loginBtn) loginBtn.hidden = false;
      return;
    }
    if (!managed.length) {
      empty.hidden = false;
      body.hidden = true;
      if (emptyText) emptyText.textContent = isAdmin
        ? 'All In One is not in any server yet, so there is no server configuration to edit.'
        : 'You need to be an owner or admin of a Matador server to configure the bot for it. Ask a server admin for permissions, or sign in with another account.';
      if (loginBtn) loginBtn.hidden = true;
      return;
    }
    empty.hidden = true;
    body.hidden = false;
    if (loginBtn) loginBtn.hidden = true;
    var select = $('#user-config-server');
    var previous = userConfigServerId || (select && select.value) || managed[0].id;
    if (select) {
      select.innerHTML = managed.map(function (server) {
        return '<option value="' + esc(server.id) + '">' + esc(server.name || 'Unnamed server') + (server.bot_present ? ' · bot active' : ' · bot not added yet') + '</option>';
      }).join('');
      if (!managed.some(function (server) { return server.id === previous; })) previous = managed[0].id;
      select.value = previous;
    }
    if (!userConfig || userConfig.server_id !== previous) await loadUserServerConfig(previous);
    else renderUserConfig();
  }

  async function loadUserServerConfig(serverId) {
    if (!serverId) return;
    userConfigServerId = serverId;
    try {
      var data = await api('/api/user/server-config?server_id=' + encodeURIComponent(serverId));
      userConfig = data || {};
      if (!Array.isArray(userConfig.disabled_commands)) userConfig.disabled_commands = [];
      if (!userConfig.command_about || typeof userConfig.command_about !== 'object') userConfig.command_about = {};
      if (!Array.isArray(userConfig.commands)) userConfig.commands = [];
      normalizeUserSystems();
      userConfig.server_id = data.server_id || serverId;
      userConfig.server_name = data.server_name || serverId;
      userConfigDirty = false;
      renderUserConfig();
    } catch (err) {
      if (err.status !== 401) toast(err.message || 'Could not load server configuration.', 'error');
      userConfig = null;
      userConfigDirty = false;
      renderUserConfig();
    }
  }

  function renderUserConfig() {
    var listWrap = $('#user-config-list');
    var stats = $('#user-config-stats');
    var meta = $('#user-config-server-meta');
    if (!listWrap) return;
    if (!userConfig) {
      if (stats) stats.textContent = '—';
      if (meta) meta.textContent = '';
      renderUserSystems();
      listWrap.innerHTML = '<div class="cmd-empty">CHOOSE A SERVER TO LOAD ITS COMMANDS.</div>';
      updateUserConfigSaveUI();
      return;
    }
    normalizeUserSystems();
    renderUserSystems();
    var commands = userConfig.commands || [];
    var disabled = userConfig.disabled_commands || [];
    var abouts = userConfig.command_about || {};
    var managed = userManagedServers();
    var server = managed.find(function (item) { return item.id === userConfig.server_id; });
    if (meta) {
      var botState = server ? (server.bot_present ? 'All In One is active in this server.' : 'All In One is not in this server yet — settings are saved and will apply once it joins.') : '';
      meta.textContent = (server ? server.name + ' · ' + server.id + ' · ' : userConfig.server_id + ' · ') + botState + ' Changes affect only this server and apply immediately after saving.';
    }
    var query = userConfigSearch.trim().toLowerCase();
    var filtered = commands.filter(function (cmd) {
      if (!query) return true;
      var haystack = [cmd.name, cmd.category_label, cmd.category, cmd.default_about, abouts[cmd.name] || ''].join(' ').toLowerCase();
      return haystack.indexOf(query) !== -1;
    });
    var disabledCount = commands.filter(function (cmd) { return disabled.indexOf(cmd.name) !== -1; }).length;
    if (stats) stats.textContent = (commands.length - disabledCount) + ' active · ' + disabledCount + ' disabled · ' + commands.length + ' total';
    if (!filtered.length) {
      listWrap.innerHTML = '<div class="cmd-empty">NO COMMANDS MATCH YOUR SEARCH.</div>';
      updateUserConfigSaveUI();
      return;
    }
    listWrap.innerHTML = filtered.map(function (cmd) {
      var enabled = disabled.indexOf(cmd.name) === -1;
      var custom = abouts[cmd.name] || '';
      var fallback = cmd.default_about || '';
      var index = commands.indexOf(cmd);
      return '<article class="cmd-row' + (enabled ? '' : ' is-disabled') + '" data-user-command-row="' + esc(cmd.name) + '">' +
        '<div class="cmd-row__main">' +
          '<span class="cmd-row__num">' + pad(index + 1) + '</span>' +
          '<div style="min-width:0"><h3 class="cmd-row__name"><span>/</span>' + esc(cmd.name) + '</h3>' +
          '<span class="cmd-row__meta">' + esc(cmd.category_label || cmd.category || '') + '</span></div>' +
        '</div>' +
        '<div class="cmd-row__about">' +
          '<input type="text" data-user-command-about="' + esc(cmd.name) + '" value="' + esc(custom) + '" placeholder="' + esc(fallback) + '" maxlength="300" aria-label="Description for /' + esc(cmd.name) + ' in this server">' +
          '<small>' + esc(cmd.usage || ('/' + cmd.name)) + (custom ? ' · custom description' : ' · default description') + '</small>' +
        '</div>' +
        '<div class="cmd-row__side">' +
          '<label class="switch-row" title="Enable or disable command in this server">' +
            '<input type="checkbox" data-user-command-toggle="' + esc(cmd.name) + '"' + (enabled ? ' checked' : '') + '>' +
            '<span class="switch"></span><span><strong data-user-command-state>' + (enabled ? 'ACTIVE' : 'PAUSED') + '</strong></span>' +
          '</label>' +
          '<button type="button" class="cmd-row__reset" data-user-command-reset="' + esc(cmd.name) + '">RESET</button>' +
        '</div>' +
      '</article>';
    }).join('');
    updateUserConfigSaveUI();
  }

  function updateUserConfigRow(name) {
    var row = $('[data-user-command-row="' + name + '"]');
    if (!row || !userConfig) return;
    var disabled = userConfig.disabled_commands || [];
    var abouts = userConfig.command_about || {};
    var enabled = disabled.indexOf(name) === -1;
    row.classList.toggle('is-disabled', !enabled);
    var toggle = $('[data-user-command-toggle="' + name + '"]', row);
    if (toggle) toggle.checked = enabled;
    var state = $('[data-user-command-state]', row);
    if (state) state.textContent = enabled ? 'ACTIVE' : 'PAUSED';
    var input = $('[data-user-command-about="' + name + '"]', row);
    var custom = abouts[name] || '';
    if (input && input.value !== custom) input.value = custom;
    var small = $('.cmd-row__about small', row);
    if (small) {
      var usage = small.textContent.split(' · ')[0];
      small.textContent = usage + (custom ? ' · custom description' : ' · default description');
    }
    var commands = userConfig.commands || [];
    var disabledCount = commands.filter(function (cmd) { return disabled.indexOf(cmd.name) !== -1; }).length;
    var stats = $('#user-config-stats');
    if (stats) stats.textContent = (commands.length - disabledCount) + ' active · ' + disabledCount + ' disabled · ' + commands.length + ' total';
  }

  function setUserCommandEnabled(name, enabled) {
    if (!userConfig) return;
    var set = (userConfig.disabled_commands || []).filter(function (item) { return item !== name; });
    if (!enabled) set.push(name);
    userConfig.disabled_commands = set;
    updateUserConfigRow(name);
    markUserConfigDirty();
  }

  function setUserCommandAbout(name, value) {
    if (!userConfig) return;
    if (!userConfig.command_about || typeof userConfig.command_about !== 'object') userConfig.command_about = {};
    var text = String(value || '').trim();
    if (text) userConfig.command_about[name] = text;
    else delete userConfig.command_about[name];
    var row = $('[data-user-command-row="' + name + '"]');
    if (row) {
      var small = $('.cmd-row__about small', row);
      if (small) {
        var usage = small.textContent.split(' · ')[0];
        small.textContent = usage + (text ? ' · custom description' : ' · default description');
      }
    }
    markUserConfigDirty();
  }

  function resetUserCommand(name) {
    if (!userConfig) return;
    if (userConfig.command_about) delete userConfig.command_about[name];
    var row = $('[data-user-command-row="' + name + '"]');
    if (row) {
      var input = $('[data-user-command-about="' + name + '"]', row);
      if (input) input.value = '';
    }
    updateUserConfigRow(name);
    markUserConfigDirty();
  }

  async function saveUserConfig() {
    if (!userConfig || !userConfig.server_id || userConfigSaving) return;
    userConfigSaving = true;
    updateUserConfigSaveUI();
    try {
      var saved = await api('/api/user/server-config', {
        method: 'PUT',
        body: JSON.stringify({
          server_id: userConfig.server_id,
          disabled_commands: userConfig.disabled_commands || [],
          command_about: userConfig.command_about || {},
          verification: userConfig.verification || {},
          welcome: userConfig.welcome || {},
          tickets: userConfig.tickets || {}
        })
      });
      userConfig.disabled_commands = saved.disabled_commands || [];
      userConfig.command_about = saved.command_about || {};
      if (saved.verification) userConfig.verification = saved.verification;
      if (saved.welcome) userConfig.welcome = saved.welcome;
      if (saved.tickets) userConfig.tickets = saved.tickets;
      normalizeUserSystems();
      userConfigDirty = false;
      toast('Server settings saved for ' + (saved.server_name || userConfig.server_name || 'your server') + '.', 'ok');
    } catch (err) {
      if (err.status !== 401) toast(err.message || 'Could not save server settings.', 'error');
    } finally {
      userConfigSaving = false;
      renderUserConfig();
    }
  }

  /* ---------- Overview & audit ---------- */

  function renderOverview() {
    if (!overview) return;
    var s = overview.stats || {};
    var bot = overview.bot || {};
    var auth = overview.auth || {};
    var cards = [
      { value: formatNumber(s.servers || 0), label: 'SERVERS', note: 'visible to the bot', cls: ' stat-card--accent' },
      { value: formatNumber(s.unique_members || 0), label: 'UNIQUE MEMBERS', note: 'across those servers', cls: '' },
      { value: formatNumber(s.commands_run || 0), label: 'COMMANDS RUN', note: 'since startup', cls: '' },
      { value: formatNumber(s.interactions || 0), label: 'INTERACTIONS', note: 'handled live', cls: '' },
      { value: formatNumber(s.messages_sent || 0), label: 'MESSAGES SENT', note: 'replies and notices', cls: '' },
      { value: (s.commands_available != null ? s.commands_available : '—') + ' / ' + (s.commands_total != null ? s.commands_total : '—'), label: 'ACTIVE COMMANDS', note: 'available now', cls: '' },
      { value: formatDuration(s.uptime_seconds || 0), label: 'UPTIME', note: 'without restarts', cls: '' },
      { value: 'v' + (bot.version || s.version || '—'), label: 'VERSION', note: 'All In One', cls: ' stat-card--dark' }
    ];
    $('#overview-stats').innerHTML = cards.map(function (card) {
      return '<article class="stat-card' + card.cls + '">' +
        '<span class="stat-card__value">' + esc(card.value) + '</span>' +
        '<span class="stat-card__label">' + esc(card.label) + '</span>' +
        '<span class="stat-card__note">' + esc(card.note) + '</span>' +
      '</article>';
    }).join('');

    var servers = overview.servers || [];
    $('#servers-count').textContent = servers.length + ' server' + (servers.length === 1 ? '' : 's');
    var tbody = $('#servers-table tbody');
    if (tbody) {
      if (!servers.length) {
        tbody.innerHTML = '<tr><td colspan="4" class="empty-row">The bot does not see any servers yet.</td></tr>';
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
        ['Name', '@' + esc(bot.handle || '—') + ' · ' + esc(bot.name || '—')],
        ['Bot ID', '<span class="mono-cell">' + esc(bot.id || '—') + '</span>'],
        ['App ID', '<span class="mono-cell">' + esc(bot.app_id || '—') + '</span>'],
        ['API', '<span class="mono-cell">' + esc(bot.base_url || '—') + '</span>'],
        ['Gateway', online ? '<span class="badge badge--ok">CONNECTED</span>' : '<span class="badge badge--warn">DISCONNECTED</span>'],
        ['Reconnects', formatNumber(gateway.reconnects || 0)],
        ['Invite', '<a href="' + esc(bot.invite_url || '#') + '" target="_blank" rel="noopener">Open link ↗</a>'],
        ['Support', '<a href="' + esc(bot.support_url || '#') + '" target="_blank" rel="noopener">Open link ↗</a>'],
        ['Public site', '<a href="' + esc(bot.public_url || '/') + '" target="_blank" rel="noopener">' + esc(bot.public_url || '/') + ' ↗</a>'],
        ['Active sessions', formatNumber(auth.sessions_active || 0)]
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
        topWrap.innerHTML = '<div class="editor-empty">No commands recorded in the counter yet.</div>';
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
        recentWrap.innerHTML = '<div class="editor-empty">No activity recorded yet.</div>';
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
    if (botStatus) botStatus.textContent = online ? ('Connected · ' + (s.servers || 0) + ' server' + ((s.servers || 0) === 1 ? '' : 's')) : 'Disconnected from gateway';
  }

  function serverIconMarkup(server) {
    var initial = String(server.name || '?').trim().charAt(0).toUpperCase() || '?';
    var url = String(server.icon_url || '').trim();
    if (/^https?:\/\//i.test(url)) {
      return '<span class="server-icon avatar--image" style="background-image:url(\'' + esc(url).replace(/'/g, '%27') + '\')" aria-hidden="true">' + esc(initial) + '</span>';
    }
    return '<span class="server-icon" aria-hidden="true">' + esc(initial) + '</span>';
  }

  function renderServers() {
    var data = serversData || {};
    var botServers = data.bot_servers || [];
    var userServers = data.user_servers || [];
    var linkedUser = data.matador || matador;
    var summary = $('#servers-summary');
    if (summary) {
      var cards = [
        { label: 'BOT SERVERS', value: formatNumber(botServers.length), note: 'visible through the gateway' },
        { label: 'YOUR SERVERS', value: linkedUser ? formatNumber(userServers.length) : '—', note: linkedUser ? 'connected with Matador' : 'sign in with Matador' },
        { label: 'SHARED', value: linkedUser ? formatNumber(data.shared_count || 0) : '—', note: 'servers with All In One' }
      ];
      summary.innerHTML = cards.map(function (card) {
        return '<article class="server-summary__card"><span class="server-summary__value">' + esc(card.value) + '</span><span class="server-summary__label mono">' + esc(card.label) + '</span><span class="server-summary__note">' + esc(card.note) + '</span></article>';
      }).join('');
    }
    var loginBtn = $('#servers-login');
    if (loginBtn) loginBtn.hidden = !!linkedUser;

    var botWrap = $('#bot-servers-list');
    var botCount = $('#bot-servers-count');
    if (botCount) botCount.textContent = botServers.length + ' server' + (botServers.length === 1 ? '' : 's');
    if (botWrap) {
      if (!botServers.length) {
        botWrap.innerHTML = '<div class="editor-empty">The bot is not visible in any server yet.</div>';
      } else {
        botWrap.innerHTML = botServers.map(function (server) {
          return '<article class="server-card">' +
            '<div class="server-card__head">' + serverIconMarkup(server) +
              '<div class="server-card__name"><strong>' + esc(server.name || 'Unnamed server') + '</strong><span class="mono">' + esc(server.id || '') + '</span></div>' +
              '<span class="badge badge--ok">BOT ACTIVE</span>' +
            '</div>' +
            (server.about ? '<p class="server-card__about">' + esc(server.about) + '</p>' : '') +
            '<div class="server-card__stats">' +
              '<span><strong>' + formatNumber(server.members || 0) + '</strong><small>MEMBERS</small></span>' +
              '<span><strong>' + formatNumber(server.channels || 0) + '</strong><small>CHANNELS</small></span>' +
              '<span><strong>' + formatNumber(server.roles || 0) + '</strong><small>ROLES</small></span>' +
            '</div>' +
          '</article>';
        }).join('');
      }
    }

    var userWrap = $('#user-servers-list');
    var userCount = $('#user-servers-count');
    if (userCount) userCount.textContent = linkedUser ? (userServers.length + ' server' + (userServers.length === 1 ? '' : 's')) : 'not linked';
    if (userWrap) {
      if (!linkedUser) {
        userWrap.innerHTML = '<div class="editor-empty">Sign in with Matador to compare your servers with the bot and invite it where it is missing.</div>' +
          '<a class="btn btn--gold btn--sm" href="/api/auth/matador/start"><span>CONTINUE WITH MATADOR</span><i>→</i></a>';
      } else if (!userServers.length) {
        userWrap.innerHTML = '<div class="editor-empty">Matador returned no servers for this account.</div>';
      } else {
        userWrap.innerHTML = userServers.map(function (server) {
          var badges = '';
          if (server.owner) badges += '<span class="badge badge--gold">OWNER</span>';
          else if (server.is_admin) badges += '<span class="badge">ADMIN</span>';
          if (server.bot_present) badges += '<span class="badge badge--ok">BOT ACTIVE</span>';
          var action = server.bot_present
            ? '<span class="server-card__state mono">All In One is here</span>'
            : '<a class="btn btn--gold btn--sm" href="' + esc(server.invite_url || '#') + '" target="_blank" rel="noopener"><span>ADD BOT</span><i>↗</i></a>';
          return '<article class="server-card">' +
            '<div class="server-card__head">' + serverIconMarkup(server) +
              '<div class="server-card__name"><strong>' + esc(server.name || 'Unnamed server') + '</strong><span class="mono">' + esc(server.id || '') + '</span></div>' +
              '<div class="server-card__badges">' + badges + '</div>' +
            '</div>' +
            '<div class="server-card__foot">' + action + '</div>' +
          '</article>';
        }).join('');
      }
    }
  }

  function renderAudit() {
    var tbody = $('#audit-list');
    if (!tbody) return;
    if (!auditEntries.length) {
      tbody.innerHTML = '<tr><td colspan="4" class="empty-row">No audit events.</td></tr>';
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
      ? 'Password stored in database (hash + salt)'
      : auth.password_mode === 'env'
        ? 'DASHBOARD_PASSWORD environment variable'
        : 'Not configured';
    var linkedUser = auth.matador || matador;
    var rows = [
      ['Access mode', esc(modeLabel)],
      ['Access role', role === 'admin' ? 'Owner' : 'User'],
      ['Matador account', linkedUser ? '@' + esc(linkedUser.username || linkedUser.name || '—') : 'Not linked'],
      ['Active sessions', formatNumber(auth.sessions_active || 0)],
      ['Session duration', formatDuration(auth.session_ttl_seconds || 0)],
      ['Version', 'v' + esc(bot.version || '—')],
      ['Public site', esc(bot.public_url || '—')],
      ['Host', esc(window.location.host || '—')]
    ];
    if (authStatus && authStatus.matador_redirect_uri) {
      rows.push(['OAuth redirect URI', '<span class="mono-cell">' + esc(authStatus.matador_redirect_uri) + '</span>']);
    }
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
    if (!window.confirm('Reset this section to defaults? Changes apply when you save.')) return;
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
      toast('Section reset. Remember to save your changes.', 'ok');
    } catch (err) {
      if (err.status !== 401) toast(err.message || 'Could not load defaults.', 'error');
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
    if (!current || !next) { fail('Fill in every field.'); return; }
    if (next.length < 8) { fail('The new password must be at least 8 characters.'); return; }
    if (next !== confirm) { fail('New passwords do not match.'); return; }
    setBusy('#pw-submit', true);
    try {
      await api('/api/admin/password', { method: 'POST', body: JSON.stringify({ current_password: current, new_password: next }) });
      $('#password-form').reset();
      toast('Password updated. Other sessions have been signed out.', 'ok');
      await refreshOverview();
    } catch (err) {
      if (err.status !== 401) fail(err.message || 'Could not update the password.');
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
        toggle.textContent = show ? 'HIDE' : 'SHOW';
        toggle.setAttribute('aria-label', show ? 'Hide password' : 'Show password');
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
      var userCmdReset = event.target.closest('[data-user-command-reset]');
      if (userCmdReset && userConfig) {
        resetUserCommand(userCmdReset.getAttribute('data-user-command-reset'));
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
        return;
      }
      if (el.id === 'user-config-search') {
        userConfigSearch = el.value || '';
        renderUserConfig();
        return;
      }
      if (el.matches('[data-user-command-about]')) {
        setUserCommandAbout(el.getAttribute('data-user-command-about'), el.value);
        return;
      }
      if (el.matches('[data-user-config-bind]')) {
        if (el.type === 'checkbox') return;
        if (el.tagName === 'SELECT') return;
        setUserConfigValue(el.getAttribute('data-user-config-bind'), el.value);
      }
    });
    document.addEventListener('change', function (event) {
      var el = event.target;
      if (!el || !el.matches) return;
      if (el.matches('[data-command-toggle]')) {
        setCommandEnabled(el.getAttribute('data-command-toggle'), el.checked);
        return;
      }
      if (el.matches('[data-user-command-toggle]')) {
        setUserCommandEnabled(el.getAttribute('data-user-command-toggle'), el.checked);
        return;
      }
      if (el.matches('[data-user-config-toggle]')) {
        setUserConfigValue(el.getAttribute('data-user-config-toggle'), el.checked);
        return;
      }
      if (el.matches('[data-user-config-bind]')) {
        var bindValue = el.type === 'checkbox' ? el.checked : el.value;
        if (el.getAttribute('data-user-config-bind') === 'verification.level') bindValue = parseInt(bindValue, 10) || 1;
        setUserConfigValue(el.getAttribute('data-user-config-bind'), bindValue);
        return;
      }
      if (el.id === 'user-config-server') {
        if (userConfigDirty && !window.confirm('Discard unsaved changes for this server?')) {
          el.value = userConfigServerId;
          return;
        }
        loadUserServerConfig(el.value);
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
        if (url) copyText(url, 'bot invite');
      });
    }
    var serversRefresh = $('#servers-refresh');
    if (serversRefresh) {
      serversRefresh.addEventListener('click', async function () {
        setBusy('#servers-refresh', true);
        await loadServers();
        setBusy('#servers-refresh', false);
        toast('Servers refreshed.', 'ok');
      });
    }

    var userConfigSave = $('#user-config-save');
    if (userConfigSave) userConfigSave.addEventListener('click', saveUserConfig);
    var userConfigEnableAll = $('#user-config-enable-all');
    if (userConfigEnableAll) {
      userConfigEnableAll.addEventListener('click', function () {
        if (!userConfig) return;
        userConfig.disabled_commands = [];
        renderUserConfig();
        markUserConfigDirty();
      });
    }
    var userConfigDisableAll = $('#user-config-disable-all');
    if (userConfigDisableAll) {
      userConfigDisableAll.addEventListener('click', function () {
        if (!userConfig) return;
        if (!window.confirm('Disable all commands in this server? You can re-enable them before saving.')) return;
        userConfig.disabled_commands = (userConfig.commands || []).map(function (cmd) { return cmd.name; });
        renderUserConfig();
        markUserConfigDirty();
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
        if (!window.confirm('Disable all commands? You can re-enable them before saving.')) return;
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
        if (text && text !== '—') copyText(text, 'support URL');
      });
    }
    var copyInvite = $('#copy-invite-url');
    if (copyInvite) {
      copyInvite.addEventListener('click', function () {
        var text = $('#invite-url-readonly').textContent;
        if (text && text !== '—') copyText(text, 'bot invite');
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
          if (activeView === 'configure' && userConfigDirty) saveUserConfig();
          else if (role === 'admin' && dirty) saveConfig();
        }
      }
      if (event.key === 'Escape') closeSidebar();
    });

    window.addEventListener('beforeunload', function (event) {
      if (dirty || userConfigDirty) {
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
