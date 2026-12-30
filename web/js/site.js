/* All In One — Signal Deck · public site */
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
  var cursorReady = false;
  var cursorLoop = null;
  var toastTimer = null;

  var FEATURE_ICONS = ['i-tools', 'i-games', 'i-productivity', 'i-images', 'i-support', 'i-code'];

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
    if (el && value != null) el.innerHTML = rich(value);
  }

  function setHref(id, url, fallback) {
    var el = document.getElementById(id);
    if (el) el.setAttribute('href', safeUrl(url, fallback));
  }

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
    if (hours > 0) return hours + 'h ' + minutes + 'm';
    if (minutes > 0) return minutes + 'm';
    return seconds + 's';
  }

  function pad(num, len) {
    return String(num).padStart(len || 2, '0');
  }

  function showToast(message) {
    var el = $('#toast');
    if (!el) return;
    el.textContent = String(message || '');
    el.classList.add('is-visible');
    clearTimeout(toastTimer);
    toastTimer = setTimeout(function () { el.classList.remove('is-visible'); }, 2400);
  }

  function copyText(value, label) {
    function done() { showToast('Copied ' + (label || value)); }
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
        if (ok) done(); else showToast('Copy failed · ' + value);
      } catch (err) { showToast('Copy failed · ' + value); }
    }
    if (navigator.clipboard && navigator.clipboard.writeText) {
      navigator.clipboard.writeText(value).then(done).catch(fallback);
    } else {
      fallback();
    }
  }

  /* ---------- Notice ---------- */

  function updateNoticeOffset() {
    var notice = $('#notice');
    if (!notice || notice.hidden) {
      document.body.classList.remove('has-notice');
      html.style.removeProperty('--notice-h');
      return;
    }
    document.body.classList.add('has-notice');
    html.style.setProperty('--notice-h', notice.offsetHeight + 'px');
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
      if (/^#[0-9a-fA-F]{3,8}$/.test(value)) html.style.setProperty(map[key], value);
    });
    html.classList.toggle('no-grain', app.grain === false);
    html.classList.toggle('no-ticker', app.ticker === false);
    state.animations = app.animations !== false && !REDUCED;
    html.classList.toggle('anim', state.animations);
    state.cursor = app.custom_cursor !== false && FINE && !REDUCED;
    if (!state.cursor) html.classList.remove('cursor-on');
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
    if (!list.length) { track.innerHTML = ''; return; }
    var chunk = list.map(function (item) {
      return '<span>' + esc(item) + '</span><i>✦</i>';
    }).join('');
    track.innerHTML = chunk + chunk;
  }

  function renderGalleryCaptions(items) {
    var wrap = $('#gallery-captions');
    if (!wrap) return;
    var list = (items || []).filter(function (item) { return String(item).trim(); });
    wrap.innerHTML = list.map(function (item) {
      return '<span class="mono">' + esc(item) + '</span>';
    }).join('');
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
    wrap.innerHTML = list.map(function (item) {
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
      var icon = FEATURE_ICONS[i % FEATURE_ICONS.length];
      return '<article class="feature" data-reveal>' +
        '<span class="feature__num mono">' + pad(i + 1) + '</span>' +
        '<div class="feature__icon"><svg aria-hidden="true"><use href="#' + icon + '"></use></svg></div>' +
        '<span class="feature__tag mono">' + esc(item.tag || '') + '</span>' +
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
        '<span class="step__num mono">' + pad(i + 1) + '</span>' +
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
  }

  function renderChangelog(items) {
    var wrap = $('#changelog-list');
    if (!wrap) return;
    var list = (items || []).filter(function (item) { return item && item.version; });
    wrap.innerHTML = list.map(function (item, i) {
      var points = (item.items || []).map(function (line) { return '<li>' + rich(line) + '</li>'; }).join('');
      return '<article class="changelog-item" data-reveal>' +
        '<div class="changelog-item__head"><span class="changelog-item__version">' + esc(item.version) + '</span><span class="changelog-item__date">' + esc(item.date || '') + '</span></div>' +
        '<h3>' + rich(item.title || '') + '</h3>' +
        (points ? '<ul>' + points + '</ul>' : '') +
      '</article>';
    }).join('');
  }

  function buildCategories(commands) {
    var seen = {};
    var list = [{ key: 'all', label: 'All' }];
    (commands || []).forEach(function (cmd) {
      var key = String(cmd.category_key || 'other').toLowerCase();
      if (seen[key]) return;
      seen[key] = true;
      list.push({ key: key, label: cmd.category_label || cmd.category || key, page: cmd.category_page || 99 });
    });
    list.sort(function (a, b) {
      if (a.key === 'all') return -1;
      if (b.key === 'all') return 1;
      return (a.page || 99) - (b.page || 99);
    });
    return list;
  }

  function renderFilters() {
    var wrap = $('#command-filters');
    if (!wrap) return;
    wrap.innerHTML = state.categories.map(function (cat) {
      var active = state.filter === cat.key;
      return '<button type="button" class="filter-btn' + (active ? ' is-active' : '') + '" data-filter="' + esc(cat.key) + '" role="tab" aria-selected="' + (active ? 'true' : 'false') + '">' + esc(cat.label) + '</button>';
    }).join('');
  }

  function filteredCommands() {
    var query = state.search.trim().toLowerCase();
    return state.commands.filter(function (cmd) {
      var cat = String(cmd.category_key || 'other').toLowerCase();
      if (state.filter !== 'all' && cat !== state.filter) return false;
      if (!query) return true;
      var haystack = [cmd.name, cmd.about, cmd.category, cmd.category_label, cmd.usage].join(' ').toLowerCase();
      return haystack.indexOf(query) !== -1;
    });
  }

  function renderCommands() {
    var grid = $('#commands-grid');
    var empty = $('#commands-empty');
    var count = $('#command-count');
    if (!grid) return;
    var list = filteredCommands();
    if (count) {
      count.textContent = list.length + ' of ' + state.commands.length + ' commands';
    }
    if (!list.length) {
      grid.innerHTML = '';
      if (empty) {
        empty.hidden = false;
        empty.textContent = state.data && state.data.content ? (state.data.content.commands_empty || 'No commands match your search.') : 'No commands match your search.';
      }
      return;
    }
    if (empty) empty.hidden = true;
    grid.innerHTML = list.map(function (cmd) {
      var name = '/' + esc(cmd.name);
      return '<button type="button" class="command-card" data-command="/' + esc(cmd.name) + '" data-cat="' + esc(String(cmd.category_key || 'other').toLowerCase()) + '" data-cursor="copy" aria-label="Copy /' + esc(cmd.name) + '">' +
        '<span class="command-card__top"><span class="command-card__name">' + name + '</span><span class="command-card__cat">' + esc(cmd.category_label || cmd.category || '') + '</span></span>' +
        '<p class="command-card__about">' + esc(cmd.about || '') + '</p>' +
        '<span class="command-card__foot"><span>' + esc(cmd.usage || name) + '</span><span class="command-card__copy">COPY ⧉</span></span>' +
      '</button>';
    }).join('');
  }

  /* ---------- Apply data ---------- */

  function setMeta(attr, key, value) {
    if (!value) return;
    var el = document.querySelector('meta[' + attr + '="' + key + '"]');
    if (el) el.setAttribute('content', value);
  }

  function updateMeta(site, bot) {
    var base = String((bot && bot.public_url) || '').trim().replace(/\/+$/, '');
    if (!/^https?:\/\//i.test(base)) base = window.location.origin;
    var title = site.meta_title || document.title;
    var desc = site.meta_description || '';
    var image = base + '/assets/og.png';
    setMeta('name', 'description', desc);
    setMeta('property', 'og:title', title);
    setMeta('property', 'og:description', desc);
    setMeta('property', 'og:url', base + '/');
    setMeta('property', 'og:image', image);
    setMeta('name', 'twitter:title', title);
    setMeta('name', 'twitter:description', desc);
    setMeta('name', 'twitter:image', image);
    var canonical = document.querySelector('link[rel="canonical"]');
    if (canonical) canonical.setAttribute('href', base + '/');
  }

  function applyTexts(data) {
    var site = data.site || {};
    var content = data.content || {};
    var bot = data.bot || {};

    if (site.meta_title) document.title = site.meta_title;
    updateMeta(site, bot);

    setText('brand-mark', site.brand_mark);
    setText('brand-sub', site.brand_sub);
    setText('footer-brand-mark', site.brand_mark);
    setText('footer-brand-sub', site.brand_sub);

    setText('hero-kicker', site.hero_kicker);
    setText('hero-line-1', site.hero_line_1);
    setText('hero-line-2', site.hero_line_2);
    setText('hero-hand', site.hero_hand);
    setText('hero-eyebrow', site.hero_eyebrow);
    setText('hero-lede', site.hero_lede);
    setText('hero-stats-line', site.hero_stats_line);
    setText('hero-badge', site.hero_badge);
    setText('hero-badge-core', site.hero_badge_core);
    setText('hero-image-caption', site.hero_image_caption);
    setText('hero-cover-caption', site.hero_cover_caption);
    setText('hero-scroll-label', site.hero_scroll_label);
    setText('footer-note', site.footer_note);
    setText('footer-credit', site.footer_credit);
    setText('offline-title', site.offline_title);
    setText('offline-text', site.offline_text);

    var primary = $('#hero-primary');
    if (primary) primary.querySelector('span').textContent = site.hero_primary_label || 'EXPLORE COMMANDS';
    setHref('hero-primary', site.hero_primary_href, '#commands');
    var secondary = $('#hero-secondary');
    if (secondary) secondary.querySelector('span').textContent = site.hero_secondary_label || 'OPEN SUPPORT';
    setHref('hero-secondary', site.hero_secondary_href, '#support');
    var invite = $('#hero-invite');
    if (invite) {
      invite.querySelector('span').textContent = site.hero_invite_label || 'ADD TO MATADOR';
      if (bot.invite_url) invite.setAttribute('href', safeUrl(bot.invite_url));
    }

    if (content.notice_enabled === true && String(content.notice_text || '').trim()) {
      var notice = $('#notice');
      if (notice) notice.hidden = false;
      setText('notice-text', content.notice_text);
      setText('notice-link-label', content.notice_link_label || 'READ MORE');
      setHref('notice-link', content.notice_link_href, '#changelog');
    } else {
      var noticeEl = $('#notice');
      if (noticeEl) noticeEl.hidden = true;
    }
    updateNoticeOffset();

    setText('manifesto-index', content.manifesto_index);
    setText('manifesto-label', content.manifesto_label);
    setText('manifesto-meta', content.manifesto_meta);
    setHtml('manifesto-title', content.manifesto_title);
    setText('manifesto-quote', content.manifesto_quote);
    setText('manifesto-author', content.manifesto_author);
    setText('manifesto-body-1', content.manifesto_body_1);
    setText('manifesto-body-2', content.manifesto_body_2);
    setText('manifesto-hand', content.manifesto_hand);
    setText('manifesto-signature-title', content.manifesto_signature_title);
    setText('manifesto-signature-note', content.manifesto_signature_note);
    renderGalleryCaptions(content.gallery_captions);
    renderMarquee(content.manifesto_marquee);

    setText('commands-index', content.commands_index);
    setText('commands-label', content.commands_label);
    setText('commands-meta', content.commands_meta);
    setHtml('commands-title', content.commands_title);
    setText('commands-desc', content.commands_desc);
    var search = $('#command-search');
    if (search && content.commands_placeholder) search.setAttribute('placeholder', content.commands_placeholder);

    setText('features-index', content.features_index);
    setText('features-label', content.features_label);
    setText('features-meta', content.features_meta);
    setHtml('features-title', content.features_title);
    setText('features-desc', content.features_desc);
    setText('features-hand', content.features_hand);

    setText('support-index', content.support_index);
    setText('support-label', content.support_label);
    setText('support-meta', content.support_meta);
    setHtml('support-title', content.support_title);
    setText('support-desc', content.support_desc);
    setText('support-card-title', content.support_card_title);
    setText('support-card-text', content.support_card_text);
    setText('support-server-label', content.support_server_label);
    setText('support-ticket-title', content.support_ticket_title);
    setText('support-ticket-text', content.support_ticket_text);
    setText('support-cta-label', content.support_cta_label);
    setText('support-github-label', content.support_github_label);
    var supportCta = $('#support-cta');
    if (supportCta && bot.support_url) supportCta.setAttribute('href', safeUrl(bot.support_url));
    var supportGithub = $('#support-github');
    if (supportGithub && bot.github_url) supportGithub.setAttribute('href', safeUrl(bot.github_url));
    var footerGithub = $('#footer-github');
    if (footerGithub && bot.github_url) footerGithub.setAttribute('href', safeUrl(bot.github_url));

    setText('faq-index', content.faq_index);
    setText('faq-label', content.faq_label);
    setText('faq-meta', content.faq_meta);
    setHtml('faq-title', content.faq_title);
    setText('faq-desc', content.faq_desc);
    setText('faq-hand', content.faq_hand);

    setText('changelog-index', content.changelog_index);
    setText('changelog-label', content.changelog_label);
    setText('changelog-meta', content.changelog_meta);
    setHtml('changelog-title', content.changelog_title);
    setText('changelog-desc', content.changelog_desc);

    setText('cta-kicker', content.cta_kicker);
    setHtml('cta-title', content.cta_title);
    setText('cta-text', content.cta_text);
    setText('cta-primary-label', content.cta_primary_label);
    setText('cta-secondary-label', content.cta_secondary_label);
    var ctaPrimary = $('#cta-primary');
    if (ctaPrimary && bot.invite_url) ctaPrimary.setAttribute('href', safeUrl(bot.invite_url));

    renderTicker(site.ticker);
    renderStats(content.stats, data.stats);
    renderFeatures(content.features);
    renderSteps(content.support_steps);
    renderFaq(content.faq);
    renderChangelog(content.changelog);

    var connected = !!(data.stats && data.stats.gateway && data.stats.gateway.connected);
    var liveStatus = connected ? 'Bot online · ' + formatNumber((data.stats && data.stats.servers) || 0) + ' servers' : 'Bot offline';
    setText('live-status', liveStatus);
    setText('footer-live-status', liveStatus);
    var liveDot = $('#live-dot');
    var footerDot = $('#footer-live-dot');
    if (liveDot) liveDot.classList.toggle('is-off', !connected);
    if (footerDot) footerDot.classList.toggle('is-off', !connected);
  }

  function applyData(data) {
    state.data = data;
    var site = data.site || {};
    applyAppearance(data.appearance);
    applyTexts(data);

    if (site.enabled === false) {
      document.body.classList.add('is-offline');
      var offline = $('#offline');
      if (offline) offline.hidden = false;
      finishPreloader(false);
      return;
    }
    document.body.classList.remove('is-offline');

    state.commands = Array.isArray(data.commands) ? data.commands : [];
    state.categories = buildCategories(state.commands);
    state.filter = 'all';
    state.search = '';
    renderFilters();
    renderCommands();
    initReveal();
  }

  function applyFallback() {
    var fallbackTicker = ['74 COMMANDS', 'VERIFICATION', 'WELCOME MESSAGES', 'TICKETS', 'TOOLS', 'LIVE GAMES', 'REMINDERS', 'NOTES & TASKS', 'GENERATED IMAGES', 'HUMAN SUPPORT', 'OPEN SOURCE'];
    renderTicker(fallbackTicker);
    state.animations = !REDUCED;
    state.cursor = FINE && !REDUCED;
    html.classList.toggle('anim', state.animations);
    var grid = $('#commands-grid');
    if (grid) {
      grid.innerHTML = '<div class="commands-empty mono" style="grid-column:1/-1">Commands could not load right now. Refresh the page or join the support server.</div>';
    }
    setText('command-count', 'offline');
    setText('live-status', 'Bot offline');
    setText('footer-live-status', 'Bot offline');
    var dot = $('#live-dot');
    if (dot) dot.classList.add('is-off');
    var footerDot = $('#footer-live-dot');
    if (footerDot) footerDot.classList.add('is-off');
  }

  /* ---------- Counters / reveal ---------- */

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
    var nodes = $$('[data-reveal]');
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
      var duration = 850;
      var tick = function (now) {
        var progress = Math.min(1, (now - start) / duration);
        var eased = 1 - Math.pow(1 - progress, 3);
        var value = Math.round(eased * 100);
        if (countEl) countEl.textContent = pad(value, 3);
        if (barEl) barEl.style.width = (eased * 100) + '%';
        if (progress < 1) requestAnimationFrame(tick);
        else hidePreloader();
      };
      requestAnimationFrame(tick);
    } else {
      hidePreloader();
    }
  }

  function hidePreloader() {
    var preloader = $('#preloader');
    if (preloader) {
      preloader.classList.add('is-done');
      setTimeout(function () { preloader.style.display = 'none'; }, 650);
    }
    document.body.classList.remove('is-loading');
  }

  /* ---------- Cursor ---------- */

  function initCursor() {
    if (!state.cursor) {
      html.classList.remove('cursor-on');
      return;
    }
    if (cursorReady) return;
    var cursor = $('#cursor');
    if (!cursor) return;
    var dot = $('.cursor__dot', cursor);
    var ring = $('.cursor__ring', cursor);
    var label = $('#cursor-label');
    if (!dot || !ring) return;
    cursorReady = true;
    html.classList.add('cursor-on');

    var mouseX = window.innerWidth / 2;
    var mouseY = window.innerHeight / 2;
    var ringX = mouseX;
    var ringY = mouseY;
    var seen = false;

    function setLabel(el) {
      if (!el) {
        cursor.classList.remove('is-copy', 'is-link', 'is-hover');
        if (label) label.textContent = '';
        return;
      }
      var mode = el.getAttribute('data-cursor');
      var isLink = el.tagName === 'A' || el.tagName === 'BUTTON' || el.tagName === 'SUMMARY' || el.tagName === 'INPUT';
      cursor.classList.toggle('is-copy', mode === 'copy');
      cursor.classList.toggle('is-link', mode === 'link');
      cursor.classList.toggle('is-hover', mode !== 'copy' && mode !== 'link' && isLink);
      if (label) {
        if (mode === 'copy') label.textContent = 'COPY';
        else if (mode === 'link') label.textContent = 'OPEN';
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
      cursor.style.opacity = '1';
      dot.style.transform = 'translate(' + mouseX + 'px,' + mouseY + 'px) translate(-50%,-50%)';
      var target = event.target && event.target.closest ? event.target.closest('[data-cursor], a, button, summary, input') : null;
      setLabel(target);
    });
    document.addEventListener('mouseleave', function () { cursor.style.opacity = '0'; });
    document.addEventListener('mouseenter', function () { cursor.style.opacity = '1'; });

    var loop = function () {
      ringX += (mouseX - ringX) * 0.18;
      ringY += (mouseY - ringY) * 0.18;
      ring.style.transform = 'translate(' + ringX + 'px,' + ringY + 'px) translate(-50%,-50%)';
      cursorLoop = requestAnimationFrame(loop);
    };
    cursorLoop = requestAnimationFrame(loop);
  }

  /* ---------- Navigation ---------- */

  function initNav() {
    var header = $('#site-header');
    var progress = $('#scroll-progress-bar');
    var menuToggle = $('#menu-toggle');
    var mobileMenu = $('#mobile-menu');
    var lastY = window.scrollY || 0;
    var ticking = false;

    function closeMenu() {
      document.body.classList.remove('menu-open');
      if (mobileMenu) {
        mobileMenu.classList.remove('is-open');
        mobileMenu.setAttribute('aria-hidden', 'true');
      }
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
        if (section.offsetTop - 190 <= y) active = section.getAttribute('data-section');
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
    window.addEventListener('resize', updateNoticeOffset);
    onScroll();
  }

  /* ---------- Commands interactions ---------- */

  function initCommands() {
    var grid = $('#commands-grid');
    var search = $('#command-search');
    var filters = $('#command-filters');

    if (grid) {
      grid.addEventListener('click', function (event) {
        var card = event.target && event.target.closest ? event.target.closest('.command-card') : null;
        if (!card) return;
        var command = card.getAttribute('data-command');
        if (command) copyText(command, command);
      });
    }
    if (search) {
      search.addEventListener('input', function () {
        state.search = search.value || '';
        renderCommands();
      });
    }
    if (filters) {
      filters.addEventListener('click', function (event) {
        var btn = event.target && event.target.closest ? event.target.closest('.filter-btn') : null;
        if (!btn) return;
        state.filter = btn.getAttribute('data-filter') || 'all';
        renderFilters();
        renderCommands();
      });
    }
  }

  /* ---------- Boot ---------- */

  function boot() {
    initNav();
    initCommands();

    var safety = setTimeout(function () { finishPreloader(false); }, 4500);

    fetch('/api/public/site', { headers: { Accept: 'application/json' }, cache: 'no-store' })
      .then(function (response) {
        if (!response.ok) throw new Error('HTTP ' + response.status);
        return response.json();
      })
      .then(function (data) {
        applyData(data);
        clearTimeout(safety);
        initCursor();
        finishPreloader(data.appearance ? data.appearance.preloader !== false : true);
      })
      .catch(function (err) {
        console.warn('[All In One] could not load site config:', err);
        applyFallback();
        clearTimeout(safety);
        initCursor();
        initReveal();
        finishPreloader(false);
      });
  }

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', boot);
  } else {
    boot();
  }
})();
