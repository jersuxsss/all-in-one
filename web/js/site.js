/* All In One — Archivo Vivo · sitio público */
(function () {
  'use strict';

  var html = document.documentElement;
  html.classList.remove('no-js');
  html.classList.add('js');

  var $ = function (sel, ctx) { return (ctx || document).querySelector(sel); };
  var $$ = function (sel, ctx) { return Array.prototype.slice.call((ctx || document).querySelectorAll(sel)); };
  var REDUCED = !!(window.matchMedia && window.matchMedia('(prefers-reduced-motion: reduce)').matches);
  var FINE = !!(window.matchMedia && window.matchMedia('(hover: hover) and (pointer: fine)').matches);

  var state = {
    commands: [],
    categories: [],
    filter: 'all',
    search: '',
    animations: true,
    cursor: false,
    data: null
  };
  var preloaderDone = false;
  var revealObserver = null;
  var heroFx = null;
  var cursorLoop = null;
  var toastTimer = null;

  function esc(value) {
    return String(value == null ? '' : value)
      .replace(/&/g, '&amp;')
      .replace(/</g, '&lt;')
      .replace(/>/g, '&gt;')
      .replace(/"/g, '&quot;')
      .replace(/'/g, '&#39;');
  }

  function rich(value) {
    return esc(value)
      .replace(/\*(.+?)\*/g, '<em>$1</em>')
      .replace(/\n/g, '<br>');
  }

  function safeUrl(value, fallback) {
    var url = String(value == null ? '' : value).trim();
    if (!url) return fallback || '#';
    if (url.charAt(0) === '#' || url.charAt(0) === '/') return url;
    if (/^https?:\/\//i.test(url)) return url;
    return fallback || '#';
  }

  function setText(id, value) {
    var el = document.getElementById(id);
    if (el && value != null) el.textContent = String(value);
  }

  function setHtml(id, value) {
    var el = document.getElementById(id);
    if (el && value != null) el.innerHTML = value;
  }

  function setHref(id, url) {
    var el = document.getElementById(id);
    if (el) el.setAttribute('href', safeUrl(url));
  }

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

  function updateAnnounceOffset() {
    var announce = $('#announce');
    var visible = !!(announce && !announce.hidden);
    document.body.classList.toggle('has-announce', visible);
    if (visible) html.style.setProperty('--announce-h', announce.offsetHeight + 'px');
    else html.style.removeProperty('--announce-h');
  }

  function showToast(message) {
    var toast = $('#toast');
    if (!toast) return;
    toast.textContent = message;
    toast.classList.add('is-visible');
    if (toastTimer) clearTimeout(toastTimer);
    toastTimer = setTimeout(function () { toast.classList.remove('is-visible'); }, 2200);
  }

  function copyText(value, label) {
    function done() { showToast('Copiado ' + (label || value)); }
    function fallback() {
      try {
        var area = document.createElement('textarea');
        area.value = value;
        area.setAttribute('readonly', '');
        area.style.position = 'fixed';
        area.style.opacity = '0';
        document.body.appendChild(area);
        area.select();
        var ok = document.execCommand('copy');
        document.body.removeChild(area);
        if (ok) done(); else showToast('Copia manual: ' + value);
      } catch (err) {
        showToast('Copia manual: ' + value);
      }
    }
    if (navigator.clipboard && navigator.clipboard.writeText) {
      navigator.clipboard.writeText(value).then(done).catch(fallback);
    } else {
      fallback();
    }
  }

  function pad(num, len) {
    return String(num).padStart(len || 2, '0');
  }

  /* ---------- Appearance ---------- */

  function applyAppearance(app) {
    if (!app) return;
    var map = {
      ink: '--ink', ink_2: '--ink-2', ink_3: '--ink-3',
      cream: '--cream', cream_2: '--cream-2', cream_3: '--cream-3',
      gold: '--gold', amber: '--amber', rust: '--rust',
      teal: '--teal', teal_deep: '--teal-deep', cobalt: '--cobalt'
    };
    Object.keys(map).forEach(function (key) {
      var value = String(app[key] || '');
      if (/^#[0-9a-fA-F]{3,8}$/.test(value)) {
        html.style.setProperty(map[key], value);
      }
    });
    html.classList.toggle('no-grain', app.grain === false);
    html.classList.toggle('no-ticker', app.ticker === false);
    state.animations = app.animations !== false && !REDUCED;
    html.classList.toggle('anim', state.animations);
    state.cursor = app.custom_cursor !== false && FINE && !REDUCED;
    html.classList.toggle('cursor-on', state.cursor);
  }

  /* ---------- Rendering ---------- */

  function renderTicker(items) {
    var track = $('#ticker-track');
    var wrap = $('#hero-ticker');
    if (!track) return;
    var list = (items || []).filter(function (item) { return String(item).trim(); });
    if (!list.length) {
      if (wrap) wrap.hidden = true;
      return;
    }
    if (wrap) wrap.hidden = false;
    var chunk = list.map(function (item) {
      return '<span>' + esc(item) + '</span><i>✦</i>';
    }).join('');
    track.innerHTML = chunk + chunk;
  }

  function renderMarquee(items) {
    var track = $('#marquee-track');
    if (!track) return;
    var list = (items || []).filter(function (item) { return String(item).trim(); });
    if (!list.length) {
      var wrap = track.parentElement;
      if (wrap) wrap.style.display = 'none';
      return;
    }
    var chunk = list.map(function (item) {
      return '<span>' + esc(item) + '</span><i>✦</i>';
    }).join('');
    track.innerHTML = chunk + chunk;
  }

  function statValue(key, stats) {
    var value = stats ? stats[key] : null;
    if (key === 'uptime_seconds') return formatDuration(value);
    if (key === 'version') return value == null ? '—' : String(value);
    if (typeof value === 'number') return formatNumber(value);
    return value == null || value === '' ? '—' : String(value);
  }

  function renderStats(items, stats) {
    var wrap = $('#stats-grid');
    if (!wrap) return;
    var list = (items || []).filter(function (item) { return item && item.label; });
    if (!list.length) {
      wrap.innerHTML = '';
      wrap.hidden = true;
      return;
    }
    wrap.hidden = false;
    wrap.innerHTML = list.map(function (item, i) {
      var raw = stats ? stats[item.key] : null;
      var display = statValue(item.key, stats);
      var numeric = typeof raw === 'number' && item.key !== 'uptime_seconds' && item.key !== 'version' && raw >= 0;
      var shown = numeric && state.animations ? '0' : display;
      return '<article class="stat" data-reveal>' +
        '<span class="stat__value" data-stat-value' + (numeric ? ' data-count-value="' + raw + '"' : '') + '>' + esc(shown) + '</span>' +
        '<span class="stat__label">' + esc(item.label) + '</span>' +
        '<span class="stat__note">' + esc(item.note || '') + '</span>' +
      '</article>';
    }).join('');
    if (!state.animations) {
      $$('.stat__value', wrap).forEach(function (el) {
        var target = el.getAttribute('data-count-value');
        if (target != null) el.textContent = formatNumber(target);
      });
    }
  }

  function renderFeatures(items) {
    var wrap = $('#features-grid');
    if (!wrap) return;
    var list = (items || []).filter(function (item) { return item && item.title; });
    wrap.innerHTML = list.map(function (item, i) {
      return '<article class="feature" data-reveal>' +
        '<span class="feature__num">' + pad(i + 1) + '</span>' +
        '<span class="feature__tag">' + esc(item.tag || '') + '</span>' +
        '<h3>' + esc(item.title) + '</h3>' +
        '<p>' + rich(item.text || '') + '</p>' +
      '</article>';
    }).join('');
  }

  function renderSteps(items) {
    var wrap = $('#support-steps');
    if (!wrap) return;
    var list = (items || []).filter(function (item) { return item && item.title; });
    wrap.innerHTML = list.map(function (item, i) {
      return '<li class="step" data-reveal>' +
        '<span class="step__num">' + pad(i + 1) + '</span>' +
        '<div><h4>' + esc(item.title) + '</h4><p>' + rich(item.text || '') + '</p></div>' +
      '</li>';
    }).join('');
  }

  function renderFaq(items) {
    var wrap = $('#faq-list');
    if (!wrap) return;
    var list = (items || []).filter(function (item) { return item && item.question; });
    wrap.innerHTML = list.map(function (item, i) {
      return '<details class="faq-item" data-reveal' + (i === 0 ? ' open' : '') + '>' +
        '<summary><span>' + esc(item.question) + '</span><span class="faq-item__plus" aria-hidden="true"></span></summary>' +
        '<div class="faq-item__answer">' + rich(item.answer || '') + '</div>' +
      '</details>';
    }).join('');
    $$('.faq-item', wrap).forEach(function (detail) {
      detail.addEventListener('toggle', function () {
        if (!detail.open) return;
        $$('.faq-item', wrap).forEach(function (other) {
          if (other !== detail) other.open = false;
        });
      });
    });
  }

  function renderChangelog(items) {
    var wrap = $('#changelog-list');
    if (!wrap) return;
    var list = (items || []).filter(function (item) { return item && item.version; });
    wrap.innerHTML = list.map(function (item, i) {
      var lines = (item.items || []).filter(function (line) { return String(line).trim(); });
      return '<article class="change" data-reveal>' +
        '<div class="change__left">' +
          '<span class="change__version">' + esc(item.version) + '</span>' +
          '<span class="change__date">' + esc(item.date || '') + '</span>' +
          (i === 0 ? '<span class="change__badge">ÚLTIMA VERSIÓN</span>' : '') +
        '</div>' +
        '<div class="change__right">' +
          '<h3 class="change__title">' + esc(item.title || '') + '</h3>' +
          '<ul class="change__items">' + lines.map(function (line) {
            return '<li>' + rich(line) + '</li>';
          }).join('') + '</ul>' +
        '</div>' +
      '</article>';
    }).join('');
  }

  function renderFilters() {
    var wrap = $('#command-filters');
    if (!wrap) return;
    var cats = [];
    var seen = {};
    state.commands.forEach(function (cmd) {
      if (!seen[cmd.category_key]) {
        seen[cmd.category_key] = true;
        cats.push({ key: cmd.category_key, label: cmd.category_label || cmd.category || cmd.category_key });
      }
    });
    state.categories = cats;
    var buttons = [{ key: 'all', label: 'Todos' }].concat(cats);
    wrap.innerHTML = buttons.map(function (cat) {
      var active = state.filter === cat.key ? ' is-active' : '';
      return '<button type="button" class="filter' + active + '" role="tab" aria-selected="' + (state.filter === cat.key) + '" data-filter="' + esc(cat.key) + '">' + esc(cat.label) + '</button>';
    }).join('');
    $$('.filter', wrap).forEach(function (btn) {
      btn.addEventListener('click', function () {
        state.filter = btn.getAttribute('data-filter') || 'all';
        renderFilters();
        renderCommandList();
      });
    });
  }

  function renderCommandList() {
    var grid = $('#commands-grid');
    var empty = $('#commands-empty');
    var count = $('#command-count');
    if (!grid) return;
    var query = state.search.trim().toLowerCase();
    var list = state.commands.filter(function (cmd) {
      if (state.filter !== 'all' && cmd.category_key !== state.filter) return false;
      if (!query) return true;
      var haystack = [cmd.name, cmd.about, cmd.category_label, cmd.category, cmd.usage].join(' ').toLowerCase();
      return haystack.indexOf(query) !== -1;
    });
    if (count) count.textContent = list.length + ' de ' + state.commands.length + ' comandos';
    if (empty) empty.hidden = list.length > 0;
    grid.innerHTML = list.map(function (cmd, i) {
      return '<button type="button" class="command-card" data-command="/' + esc(cmd.name) + '" data-cursor="copy" aria-label="Copiar /' + esc(cmd.name) + '">' +
        '<span class="command-card__num">' + pad(i + 1) + '</span>' +
        '<span class="command-card__top"><span>' + pad(i + 1) + ' · ' + esc(cmd.category_label || cmd.category || '') + '</span><span class="command-card__cat">/' + esc(cmd.name) + '</span></span>' +
        '<h3 class="command-card__name"><span>/</span>' + esc(cmd.name) + '</h3>' +
        '<p class="command-card__about">' + esc(cmd.about || '') + '</p>' +
        '<span class="command-card__foot"><span>' + esc(cmd.usage || ('/' + cmd.name)) + '</span><span class="command-card__copy">COPIAR ↗</span></span>' +
      '</button>';
    }).join('');
    $$('.command-card', grid).forEach(function (card) {
      card.addEventListener('click', function () {
        var command = card.getAttribute('data-command') || '';
        copyText(command, command);
      });
    });
  }

  function renderTopCommands(top) {
    var wrap = $('#top-commands');
    if (!wrap) return;
    var list = (top || []).filter(function (item) { return item && item.command; }).slice(0, 6);
    if (!list.length) {
      wrap.hidden = true;
      return;
    }
    wrap.hidden = false;
    wrap.innerHTML = '<b>TOP EN VIVO</b>' + list.map(function (item) {
      return '<span class="top-chip">/' + esc(item.command) + '<span>×' + esc(item.count) + '</span></span>';
    }).join('');
  }

  function renderCommands(commands) {
    state.commands = (commands || []).filter(function (cmd) { return cmd && cmd.name && cmd.enabled !== false; });
    renderFilters();
    renderCommandList();
  }

  /* ---------- Apply config ---------- */

  function applyData(data) {
    state.data = data;
    var site = data.site || {};
    var content = data.content || {};
    var app = data.appearance || {};
    var bot = data.bot || {};
    var stats = data.stats || {};

    applyAppearance(app);

    document.title = site.meta_title || 'All In One — Archivo vivo';
    var desc = document.querySelector('meta[name="description"]');
    if (desc && site.meta_description) desc.setAttribute('content', site.meta_description);

    if (site.enabled === false) {
      document.body.classList.add('is-offline');
      var offline = $('#offline');
      if (offline) offline.hidden = false;
      setText('offline-title', site.offline_title || 'Archivo en pausa');
      setText('offline-text', site.offline_text || '');
      finishPreloader(false);
      return;
    }

    var invite = safeUrl(bot.invite_url, 'https://matador.chat');
    var support = safeUrl(bot.support_url, '#soporte');
    var github = safeUrl(bot.github_url, 'https://github.com/jersuxsss/all-in-one');

    setText('brand-mark', site.brand_mark || site.site_name);
    setText('brand-sub', site.brand_sub || '');
    setText('footer-mark', site.brand_mark || site.site_name);
    setText('footer-sub', site.brand_sub || '');
    setText('preloader-top-left', (site.site_name || 'All In One') + ' — ' + (site.brand_sub || 'Archivo Vivo'));

    setText('hero-kicker', site.hero_kicker);
    setText('hero-line-1', site.hero_line_1);
    setText('hero-line-2', site.hero_line_2);
    setText('hero-hand', site.hero_hand);
    setText('hero-eyebrow', site.hero_eyebrow);
    setText('hero-lede', site.hero_lede);
    var heroTitle = $('.hero__title');
    if (heroTitle) heroTitle.setAttribute('aria-label', [site.hero_line_1, site.hero_line_2].filter(Boolean).join(' '));
    var primary = $('#hero-primary');
    if (primary) {
      var primaryLabel = primary.querySelector('span');
      if (primaryLabel) primaryLabel.textContent = site.hero_primary_label || '';
      primary.setAttribute('href', safeUrl(site.hero_primary_href, '#comandos'));
    }
    var secondary = $('#hero-secondary');
    if (secondary) {
      var secondaryLabel = secondary.querySelector('span');
      if (secondaryLabel) secondaryLabel.textContent = site.hero_secondary_label || '';
      secondary.setAttribute('href', safeUrl(site.hero_secondary_href, '#soporte'));
    }
    var inviteBtn = $('#hero-invite');
    if (inviteBtn) {
      var inviteLabel = inviteBtn.querySelector('span');
      if (inviteLabel) inviteLabel.textContent = site.hero_invite_label || 'AÑADIR AL SERVIDOR';
      inviteBtn.setAttribute('href', invite);
    }
    var badgeText = $('#badge-text');
    if (badgeText) badgeText.textContent = site.hero_badge || '';
    setText('hero-badge-core', site.hero_badge_core);
    setText('hero-image-caption', site.hero_image_caption);
    setText('hero-cover-caption', site.hero_cover_caption);
    setText('hero-scroll-label', site.hero_scroll_label);
    setText('hero-stats-line', site.hero_stats_line);

    renderTicker(site.ticker);

    var announce = $('#announce');
    if (announce) {
      var showAnnounce = content.announcement_enabled === true && String(content.announcement_text || '').trim();
      announce.hidden = !showAnnounce;
      document.body.classList.toggle('has-announce', !!showAnnounce);
      if (showAnnounce) {
        setText('announce-text', content.announcement_text);
        var link = $('#announce-link');
        if (link) {
          if (String(content.announcement_link_label || '').trim()) {
            link.hidden = false;
            setText('announce-link-label', content.announcement_link_label);
            link.setAttribute('href', safeUrl(content.announcement_link_href, '#changelog'));
          } else {
            link.hidden = true;
          }
        }
      }
    }

    setText('manifesto-index', content.manifesto_index);
    setText('manifesto-label', content.manifesto_label);
    setText('manifesto-meta', content.manifesto_meta);
    setHtml('manifesto-title', rich(content.manifesto_title));
    setText('manifesto-quote', content.manifesto_quote);
    setText('manifesto-author', content.manifesto_author);
    setHtml('manifesto-body-1', rich(content.manifesto_body_1));
    setHtml('manifesto-body-2', rich(content.manifesto_body_2));
    setText('manifesto-signature-title', content.manifesto_signature_title);
    setText('manifesto-signature-note', content.manifesto_signature_note);
    setText('manifesto-hand', content.manifesto_hand);
    var captions = content.gallery_captions || [];
    $$('[data-gallery-caption]').forEach(function (cap) {
      var idx = Number(cap.getAttribute('data-gallery-caption'));
      var value = captions[idx] || '';
      cap.textContent = value;
      cap.hidden = !value;
    });
    renderStats(content.stats, stats);
    renderMarquee(content.manifesto_marquee);

    setText('commands-index', content.commands_index);
    setText('commands-label', content.commands_label);
    setText('commands-meta', content.commands_meta);
    setHtml('commands-title', rich(content.commands_title));
    setText('commands-desc', content.commands_desc);
    setText('commands-empty', content.commands_empty);
    var search = $('#command-search');
    if (search) {
      search.setAttribute('placeholder', content.commands_placeholder || 'Buscar comando…');
      search.addEventListener('input', function () {
        state.search = search.value || '';
        renderCommandList();
      });
    }
    renderCommands(data.commands || []);
    renderTopCommands(stats.top_commands);

    setText('features-index', content.features_index);
    setText('features-label', content.features_label);
    setText('features-meta', content.features_meta);
    setHtml('features-title', rich(content.features_title));
    setText('features-desc', content.features_desc);
    setText('features-hand', content.features_hand);
    renderFeatures(content.features);

    setText('support-index', content.support_index);
    setText('support-label', content.support_label);
    setText('support-meta', content.support_meta);
    setHtml('support-title', rich(content.support_title));
    setText('support-desc', content.support_desc);
    setText('support-server-label', content.support_server_label);
    setText('support-card-title', content.support_card_title);
    setText('support-card-text', content.support_card_text);
    setText('support-ticket-title', content.support_ticket_title);
    setText('support-ticket-text', content.support_ticket_text);
    var supportCta = $('#support-cta');
    if (supportCta) {
      var supportCtaLabel = supportCta.querySelector('span');
      if (supportCtaLabel) supportCtaLabel.textContent = content.support_cta_label || 'UNIRSE AL SOPORTE';
      supportCta.setAttribute('href', support);
      if (/^https?:/i.test(support)) supportCta.setAttribute('target', '_blank'); else supportCta.removeAttribute('target');
    }
    var supportGithub = $('#support-github');
    if (supportGithub) {
      var githubLabel = supportGithub.querySelector('span');
      if (githubLabel) githubLabel.textContent = content.support_github_label || 'VER CÓDIGO EN GITHUB';
      supportGithub.setAttribute('href', github);
    }
    var ticketsStatus = $('#tickets-status');
    if (ticketsStatus) {
      var ticketsOn = bot.tickets_enabled !== false;
      ticketsStatus.classList.toggle('is-off', !ticketsOn);
      ticketsStatus.innerHTML = '<span></span> ' + (ticketsOn ? 'TICKETS ACTIVOS' : 'TICKETS EN PAUSA');
    }
    renderSteps(content.support_steps);

    setText('faq-index', content.faq_index);
    setText('faq-label', content.faq_label);
    setText('faq-meta', content.faq_meta);
    setHtml('faq-title', rich(content.faq_title));
    setText('faq-desc', content.faq_desc);
    setText('faq-hand', content.faq_hand);
    renderFaq(content.faq);

    setText('changelog-index', content.changelog_index);
    setText('changelog-label', content.changelog_label);
    setText('changelog-meta', content.changelog_meta);
    setHtml('changelog-title', rich(content.changelog_title));
    setText('changelog-desc', content.changelog_desc);
    renderChangelog(content.changelog);

    setText('cta-kicker', content.cta_kicker);
    setHtml('cta-title', rich(content.cta_title));
    setText('cta-text', content.cta_text);
    var ctaPrimary = $('#cta-primary');
    if (ctaPrimary) {
      var ctaLabel = ctaPrimary.querySelector('span');
      if (ctaLabel) ctaLabel.textContent = content.cta_primary_label || 'AÑADIR ALL IN ONE';
      ctaPrimary.setAttribute('href', invite);
    }
    setText('cta-secondary-label', content.cta_secondary_label || 'ABRIR EL DASHBOARD');

    var mobileInvite = $('#mobile-invite');
    if (mobileInvite) {
      var mobileLabel = mobileInvite.querySelector('span');
      if (mobileLabel) mobileLabel.textContent = site.hero_invite_label || 'AÑADIR AL SERVIDOR';
      mobileInvite.setAttribute('href', invite);
    }
    var mobileGithub = $('#mobile-github');
    if (mobileGithub) mobileGithub.setAttribute('href', github);
    var mobileSupport = $('#mobile-support');
    if (mobileSupport) {
      mobileSupport.setAttribute('href', support);
      if (/^https?:/i.test(support)) { mobileSupport.setAttribute('target', '_blank'); mobileSupport.setAttribute('rel', 'noopener'); }
    }
    setHref('footer-github', github);

    setText('footer-note', site.footer_note);
    setText('footer-credit', site.footer_credit);
    setText('footer-year', String(new Date().getFullYear()));

    updateAnnounceOffset();
  }

  function applyFallback() {
    var fallbackTicker = ['71 COMANDOS', 'HERRAMIENTAS', 'JUEGOS EN VIVO', 'RECORDATORIOS', 'NOTAS Y TAREAS', 'IMÁGENES GENERADAS', 'SOPORTE HUMANO', 'CÓDIGO ABIERTO'];
    renderTicker(fallbackTicker);
    var grid = $('#commands-grid');
    if (grid) {
      grid.innerHTML = '<div class="commands-empty mono" style="grid-column:1/-1">No se pudieron cargar los comandos ahora mismo. Recarga la página o entra al servidor de soporte.</div>';
    }
    var count = $('#command-count');
    if (count) count.textContent = 'sin conexión';
  }

  /* ---------- Preloader ---------- */

  function finishPreloader(animated) {
    if (preloaderDone) return;
    preloaderDone = true;
    var preloader = $('#preloader');
    var enableAnimation = animated !== false && state.animations && !REDUCED;
    if (preloader && enableAnimation) {
      var countEl = $('#preloader-count');
      var barEl = $('#preloader-bar');
      var start = performance.now();
      var duration = 950;
      var tick = function (now) {
        var progress = Math.min(1, (now - start) / duration);
        var eased = 1 - Math.pow(1 - progress, 3);
        var value = Math.round(eased * 100);
        if (countEl) countEl.textContent = pad(value, 3);
        if (barEl) barEl.style.width = (eased * 100) + '%';
        if (progress < 1) requestAnimationFrame(tick);
        else revealAfterPreloader();
      };
      requestAnimationFrame(tick);
    } else {
      if (preloader) preloader.classList.add('is-done');
      revealAfterPreloader();
    }
  }

  function revealAfterPreloader() {
    var preloader = $('#preloader');
    if (preloader) {
      preloader.classList.add('is-done');
      setTimeout(function () { preloader.style.display = 'none'; }, 650);
    }
    document.body.classList.remove('is-loading');
    document.body.classList.add('is-ready');
    initReveal();
  }

  /* ---------- Reveal & count-up ---------- */

  function animateCount(el) {
    var target = Number(el.getAttribute('data-count-value'));
    if (!isFinite(target)) return;
    if (!state.animations) { el.textContent = formatNumber(target); return; }
    var start = performance.now();
    var duration = 1250;
    var step = function (now) {
      var progress = Math.min(1, (now - start) / duration);
      var eased = 1 - Math.pow(1 - progress, 3);
      el.textContent = formatNumber(Math.round(target * eased));
      if (progress < 1) requestAnimationFrame(step);
    };
    requestAnimationFrame(step);
  }

  function initReveal() {
    var nodes = $$('[data-reveal], [data-words]');
    if (!state.animations || !('IntersectionObserver' in window)) {
      nodes.forEach(function (node) {
        node.classList.add('is-visible');
        var val = node.querySelector ? node.querySelector('[data-count-value]') : null;
        if (val) val.textContent = formatNumber(val.getAttribute('data-count-value'));
      });
      return;
    }
    if (!revealObserver) {
      revealObserver = new IntersectionObserver(function (entries) {
        entries.forEach(function (entry) {
          if (!entry.isIntersecting) return;
          var el = entry.target;
          el.classList.add('is-visible');
          $$('[data-count-value]', el).forEach(function (counter) {
            if (counter.getAttribute('data-counted')) return;
            counter.setAttribute('data-counted', '1');
            animateCount(counter);
          });
          revealObserver.unobserve(el);
        });
      }, { threshold: 0.12, rootMargin: '0px 0px -6% 0px' });
    }
    nodes.forEach(function (node) {
      if (node.classList.contains('is-visible')) return;
      revealObserver.observe(node);
    });
  }

  /* ---------- Hero canvas ---------- */

  function startHeroFx() {
    var canvas = $('#hero-fx');
    if (!canvas || REDUCED || !state.animations) return;
    var ctx = canvas.getContext('2d');
    if (!ctx) return;
    var width = 0;
    var height = 0;
    var dpr = Math.min(window.devicePixelRatio || 1, 2);
    var particles = [];
    var rings = 0;
    var running = true;
    var visible = true;
    var raf = null;

    function cssVar(name) {
      return getComputedStyle(html).getPropertyValue(name).trim() || '#d9a441';
    }
    function hexToRgb(hex) {
      var value = hex.replace('#', '');
      if (value.length === 3) value = value.charAt(0) + value.charAt(0) + value.charAt(1) + value.charAt(1) + value.charAt(2) + value.charAt(2);
      var num = parseInt(value, 16);
      if (!isFinite(num)) return [217, 164, 65];
      return [(num >> 16) & 255, (num >> 8) & 255, num & 255];
    }
    var palette = [cssVar('--gold'), cssVar('--teal'), cssVar('--cream')].map(hexToRgb);

    function resize() {
      var rect = canvas.getBoundingClientRect();
      width = Math.max(1, rect.width);
      height = Math.max(1, rect.height);
      canvas.width = Math.round(width * dpr);
      canvas.height = Math.round(height * dpr);
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      var desired = Math.max(24, Math.min(60, Math.round(width * height / 24000)));
      particles = [];
      for (var i = 0; i < desired; i++) {
        particles.push({
          x: Math.random() * width,
          y: Math.random() * height,
          vx: (Math.random() - 0.5) * 0.16,
          vy: (Math.random() - 0.5) * 0.16,
          r: Math.random() * 1.6 + 0.4,
          color: palette[i % palette.length],
          alpha: Math.random() * 0.45 + 0.2
        });
      }
    }

    function draw(now) {
      if (!running) return;
      if (!visible) { raf = requestAnimationFrame(draw); return; }
      ctx.clearRect(0, 0, width, height);
      var cx = width * 0.7;
      var cy = height * 0.42;
      rings += 0.0012;
      for (var r = 0; r < 3; r++) {
        var radius = Math.min(width, height) * (0.2 + r * 0.12);
        ctx.beginPath();
        ctx.ellipse(cx, cy, radius * 1.35, radius * 0.52, rings + r * 0.7, 0, Math.PI * 2);
        ctx.strokeStyle = 'rgba(' + palette[0].join(',') + ',' + (0.14 - r * 0.025) + ')';
        ctx.lineWidth = 1;
        ctx.stroke();
      }
      for (var i = 0; i < particles.length; i++) {
        var p = particles[i];
        p.x += p.vx;
        p.y += p.vy;
        if (p.x < -20) p.x = width + 20;
        if (p.x > width + 20) p.x = -20;
        if (p.y < -20) p.y = height + 20;
        if (p.y > height + 20) p.y = -20;
        for (var j = i + 1; j < particles.length; j++) {
          var q = particles[j];
          var dx = p.x - q.x;
          var dy = p.y - q.y;
          var dist = dx * dx + dy * dy;
          if (dist < 15000) {
            var alpha = (1 - dist / 15000) * 0.12;
            ctx.beginPath();
            ctx.moveTo(p.x, p.y);
            ctx.lineTo(q.x, q.y);
            ctx.strokeStyle = 'rgba(' + palette[0].join(',') + ',' + alpha + ')';
            ctx.lineWidth = 0.7;
            ctx.stroke();
          }
        }
        ctx.beginPath();
        ctx.arc(p.x, p.y, p.r, 0, Math.PI * 2);
        ctx.fillStyle = 'rgba(' + p.color.join(',') + ',' + p.alpha + ')';
        ctx.fill();
      }
      raf = requestAnimationFrame(draw);
    }

    resize();
    window.addEventListener('resize', resize);
    if ('IntersectionObserver' in window) {
      new IntersectionObserver(function (entries) {
        visible = entries[0] ? entries[0].isIntersecting : true;
      }, { threshold: 0.02 }).observe(canvas);
    }
    document.addEventListener('visibilitychange', function () {
      running = !document.hidden;
      if (running) { if (raf) cancelAnimationFrame(raf); raf = requestAnimationFrame(draw); }
    });
    raf = requestAnimationFrame(draw);
    heroFx = { stop: function () { running = false; if (raf) cancelAnimationFrame(raf); } };
  }

  /* ---------- Cursor ---------- */

  function initCursor() {
    if (!state.cursor) return;
    var cursor = $('#cursor');
    var label = $('#cursor-label');
    if (!cursor) return;
    var dot = $('.cursor__dot', cursor);
    var ring = $('.cursor__ring', cursor);
    var mouseX = window.innerWidth / 2;
    var mouseY = window.innerHeight / 2;
    var ringX = mouseX;
    var ringY = mouseY;
    var seen = false;

    function setLabel(el) {
      if (!el) return;
      var mode = el.getAttribute('data-cursor');
      var isLink = el.tagName === 'A' || el.tagName === 'BUTTON' || el.tagName === 'SUMMARY' || el.tagName === 'INPUT';
      cursor.classList.toggle('is-copy', mode === 'copy');
      cursor.classList.toggle('is-link', mode === 'link');
      cursor.classList.toggle('is-hover', mode !== 'copy' && mode !== 'link' && isLink);
      if (label) {
        if (mode === 'copy') label.textContent = 'COPIAR';
        else if (mode === 'link') label.textContent = 'ABRIR';
        else label.textContent = '';
      }
    }

    document.addEventListener('mousemove', function (event) {
      mouseX = event.clientX;
      mouseY = event.clientY;
      if (!seen) {
        seen = true;
        ringX = mouseX;
        ringY = mouseY;
      }
      if (dot) dot.style.transform = 'translate(' + mouseX + 'px,' + mouseY + 'px) translate(-50%,-50%)';
      var target = event.target && event.target.closest ? event.target.closest('[data-cursor], a, button, summary, input') : null;
      setLabel(target);
    });
    document.addEventListener('mouseleave', function () { cursor.style.opacity = '0'; });
    document.addEventListener('mouseenter', function () { cursor.style.opacity = '1'; });

    var loop = function () {
      ringX += (mouseX - ringX) * 0.16;
      ringY += (mouseY - ringY) * 0.16;
      if (ring) ring.style.transform = 'translate(' + ringX + 'px,' + ringY + 'px) translate(-50%,-50%)';
      cursorLoop = requestAnimationFrame(loop);
    };
    cursorLoop = requestAnimationFrame(loop);
  }

  /* ---------- Navigation & scroll ---------- */

  function initNav() {
    var header = $('#site-header');
    var progress = $('#scroll-progress-bar');
    var menuToggle = $('#menu-toggle');
    var mobileMenu = $('#mobile-menu');
    var lastY = window.scrollY || 0;
    var ticking = false;

    function closeMenu() {
      document.body.classList.remove('menu-open');
      if (mobileMenu) { mobileMenu.classList.remove('is-open'); mobileMenu.setAttribute('aria-hidden', 'true'); }
      if (menuToggle) menuToggle.setAttribute('aria-expanded', 'false');
    }
    if (menuToggle && mobileMenu) {
      menuToggle.addEventListener('click', function () {
        var open = !mobileMenu.classList.contains('is-open');
        document.body.classList.toggle('menu-open', open);
        mobileMenu.classList.toggle('is-open', open);
        mobileMenu.setAttribute('aria-hidden', open ? 'false' : 'true');
        menuToggle.setAttribute('aria-expanded', open ? 'true' : 'false');
      });
      $$('a', mobileMenu).forEach(function (link) { link.addEventListener('click', closeMenu); });
      document.addEventListener('keydown', function (event) {
        if (event.key === 'Escape') closeMenu();
      });
    }

    function onScroll() {
      ticking = false;
      var y = window.scrollY || 0;
      var docHeight = document.documentElement.scrollHeight - window.innerHeight;
      if (progress) progress.style.width = (docHeight > 0 ? Math.min(100, (y / docHeight) * 100) : 0) + '%';
      if (header && !document.body.classList.contains('menu-open')) {
        if (y > 140 && y > lastY) header.classList.add('is-hidden');
        else header.classList.remove('is-hidden');
      }
      lastY = y;

      var sections = $$('[data-section]');
      var active = '';
      sections.forEach(function (section) {
        if (section.offsetTop - 170 <= y) active = section.getAttribute('data-section');
      });
      $$('.desktop-nav a[data-nav]').forEach(function (link) {
        link.classList.toggle('active', link.getAttribute('data-nav') === active);
      });
    }

    window.addEventListener('scroll', function () {
      if (!ticking) {
        ticking = true;
        requestAnimationFrame(onScroll);
      }
    }, { passive: true });
    window.addEventListener('resize', updateAnnounceOffset);
    onScroll();
  }

  /* ---------- Boot ---------- */

  function boot() {
    initNav();
    initCursor();

    var safety = setTimeout(function () { finishPreloader(false); }, 4500);

    fetch('/api/public/site', { headers: { Accept: 'application/json' }, cache: 'no-store' })
      .then(function (response) {
        if (!response.ok) throw new Error('HTTP ' + response.status);
        return response.json();
      })
      .then(function (data) {
        applyData(data);
        clearTimeout(safety);
        startHeroFx();
        finishPreloader(data.appearance ? data.appearance.preloader !== false : true);
      })
      .catch(function (err) {
        console.warn('[All In One] no se pudo cargar la configuración:', err);
        applyFallback();
        clearTimeout(safety);
        finishPreloader(false);
        startHeroFx();
      });
  }

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', boot);
  } else {
    boot();
  }
})();
