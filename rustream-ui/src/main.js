import './style.css';
import { icon } from './icons.js';
import * as api from './api.js';
import Sortable from 'sortablejs';
import {
  Player,
  EQ_BANDS,
  EQ_PRESETS,
  formatTime,
  formatDurationLong,
  formatBytes,
} from './player.js';
import { LIVE_REFILL, LiveRefill, freshTracks, remainingAfterCurrent } from './live-refill.js';

const player = new Player();
const root = document.getElementById('app');

const state = {
  currentTracks: [],
  favorites: new Set(),
  dislikes: new Set(),
  favoriteAlbums: new Set(),
  theme: 'violet',
  lyrics: null,
  lyricsTrackId: null,
  lyricsRefresh: false,
  lyricsActiveKey: null,
  npTab: 'lyrics',
  npOpen: false,
  allTracks: null,
  artists: null,
  albums: null,
  stats: null,
  playlists: null,
  me: null,
  meStats: null,
  authConfig: null,
  lastfmConfig: null,
  liveMode: false,
  liveSessionId: null,
  liveMixes: [],
  renderSeq: 0,
};

const cache = {
  artists: null,
  albums: null,
  tracks: null,
  stats: null,
  playlists: null,
  favorites: null,
  ratings: null,
  recent: null,
  meStats: null,
  liveMixes: null,
};

// ---------------------------------------------------------------------------
// Shell
// ---------------------------------------------------------------------------

root.innerHTML = `
  <div class="ambient" aria-hidden="true">
    <span class="blob blob-a"></span>
    <span class="blob blob-b"></span>
    <span class="blob blob-c"></span>
    <span class="grain"></span>
  </div>

  <header class="topbar">
    <a class="brand" href="#/home" aria-label="Rustream — на главную">
      <span class="brand-mark">${icon('wave')}</span>
      <span class="brand-name">Rustream</span>
    </a>

    <label class="searchbox">
      ${icon('search')}
      <input id="search-input" type="search" placeholder="Артисты, альбомы, треки…" autocomplete="off" />
      <kbd>Ctrl K</kbd>
    </label>

    <div class="topbar-actions">
      <button class="icon-btn" id="rescan-btn" title="Пересканировать библиотеку">${icon('refresh')}</button>
      <button class="now-playing-pill" id="np-pill" title="Открыть плеер">
        ${icon('wave')}<span>Сейчас играет</span>
      </button>
      <a class="user-btn" id="user-btn" href="#/profile" title="Профиль" aria-label="Профиль">
        <span class="user-avatar" id="user-avatar">?</span>
        <span class="user-name" id="user-name">Профиль</span>
      </a>
    </div>
  </header>

  <div class="shell">
    <nav class="nav" aria-label="Разделы">
      <div class="nav-group">
        <div class="nav-group-label">Слушать</div>
        <a href="#/home" data-nav="home" class="nav-item"><span class="nav-icon">${icon('home')}</span><span class="nav-label">Главная</span></a>
        <a href="#/search" data-nav="search" class="nav-item"><span class="nav-icon">${icon('search')}</span><span class="nav-label">Поиск</span></a>
        <a href="#/live" data-nav="live" class="nav-item"><span class="nav-icon">${icon('radio')}</span><span class="nav-label">Live</span></a>
        <a href="#/ytm" data-nav="ytm" class="nav-item"><span class="nav-icon">${icon('ytm')}</span><span class="nav-label">YouTube Music</span></a>
      </div>
      <div class="nav-group">
        <div class="nav-group-label">Медиатека</div>
        <a href="#/library" data-nav="library" class="nav-item"><span class="nav-icon">${icon('album')}</span><span class="nav-label">Обзор</span></a>
        <a href="#/artists" data-nav="artists" class="nav-item"><span class="nav-icon">${icon('person')}</span><span class="nav-label">Артисты</span></a>
        <a href="#/albums" data-nav="albums" class="nav-item"><span class="nav-icon">${icon('album')}</span><span class="nav-label">Альбомы</span></a>
        <a href="#/tracks" data-nav="tracks" class="nav-item"><span class="nav-icon">${icon('music')}</span><span class="nav-label">Треки</span></a>
        <a href="#/playlists" data-nav="playlists" class="nav-item"><span class="nav-icon">${icon('playlist')}</span><span class="nav-label">Плейлисты</span></a>
        <a href="#/favorites" data-nav="favorites" class="nav-item"><span class="nav-icon">${icon('heart')}</span><span class="nav-label">Избранное</span></a>
      </div>
      <div class="nav-group">
        <div class="nav-group-label">Вы</div>
        <a href="#/stats" data-nav="stats" class="nav-item"><span class="nav-icon">${icon('chart')}</span><span class="nav-label">Статистика</span></a>
        <a href="#/profile" data-nav="profile" class="nav-item"><span class="nav-icon">${icon('person')}</span><span class="nav-label">Профиль</span></a>
      </div>
      <div class="nav-spacer"></div>
      <div class="nav-hint">
        <span class="dot"></span>
        <span>Локальная библиотека</span>
      </div>
    </nav>

    <main id="view" class="view" tabindex="-1"></main>
  </div>

  <footer class="playerbar" id="playerbar">
    <div class="pb-left">
      <button class="pb-cover" id="pb-cover" data-action="nowplaying" title="Открыть плеер">
        <span class="cover-fallback">${icon('music')}</span>
        <img id="pb-cover-img" alt="" />
        <span class="pb-cover-overlay">${icon('play')}</span>
      </button>
      <div class="pb-meta" data-action="nowplaying" title="Открыть плеер">
        <div class="pb-title" id="pb-title">Ничего не играет</div>
        <div class="pb-artist" id="pb-artist">Выберите трек</div>
      </div>
      <button class="icon-btn like-btn" id="pb-like" data-action="like-current" title="В избранное">${icon('heartOutline')}</button>
      <button class="icon-btn dislike-btn" id="pb-dislike" data-action="dislike-current" title="Не нравится">${icon('thumbDownOutline')}</button>
    </div>

    <div class="pb-center">
      <div class="pb-controls">
        <button class="icon-btn" id="shuffle-btn" data-action="shuffle" title="Перемешать">${icon('shuffle')}</button>
        <button class="icon-btn" data-action="prev" title="Предыдущий">${icon('prev')}</button>
        <button class="play-btn" id="play-btn" data-action="toggle" title="Играть">${icon('play')}</button>
        <button class="icon-btn" data-action="next" title="Следующий">${icon('next')}</button>
        <button class="icon-btn" id="repeat-btn" data-action="repeat" title="Повтор">${icon('repeat')}</button>
      </div>
      <div class="pb-seek">
        <span class="time" id="cur-time">0:00</span>
        <div class="seek">
          <div class="seek-buffer" id="seek-buffer"></div>
          <div class="seek-fill" id="seek-fill"></div>
          <input type="range" id="seek" min="0" max="100" value="0" step="0.1" aria-label="Позиция" />
        </div>
        <span class="time" id="total-time">0:00</span>
      </div>
    </div>

    <div class="pb-right">
      <div class="pb-quality" id="pb-quality" title="Параметры текущего потока">
        <span class="quality-chip" id="quality-format">—</span>
        <span class="quality-chip ytm-chip" id="pb-source" hidden title="Источник: YouTube Music">YouTube</span>
        <span class="quality-text" id="quality-detail"></span>
      </div>
      <button class="icon-btn" id="lyrics-btn" data-action="open-lyrics" title="Текст песни">${icon('lyrics')}</button>
      <button class="icon-btn" id="eq-btn" data-action="open-eq" title="Эквалайзер">${icon('equalizer')}</button>
      <button class="icon-btn" id="queue-btn" data-action="open-queue" title="Очередь">${icon('queue')}</button>
      <div class="volume">
        <button class="icon-btn" id="volume-btn" data-action="mute" title="Звук">${icon('volumeUp')}</button>
        <input type="range" id="volume" min="0" max="100" value="${player.volumePercent}" aria-label="Громкость" />
      </div>
    </div>
  </footer>

  <nav class="tabbar" aria-label="Основное меню">
    <a href="#/home" data-tab="home" class="tab-item"><span class="tab-icon">${icon('home')}</span><span class="tab-label">Главная</span></a>
    <a href="#/search" data-tab="search" class="tab-item"><span class="tab-icon">${icon('search')}</span><span class="tab-label">Поиск</span></a>
    <a href="#/library" data-tab="library" class="tab-item"><span class="tab-icon">${icon('album')}</span><span class="tab-label">Медиатека</span></a>
    <a href="#/profile" data-tab="profile" class="tab-item"><span class="tab-icon">${icon('person')}</span><span class="tab-label">Профиль</span></a>
  </nav>

  <div class="np" id="np" hidden>
    <div class="np-backdrop" data-action="close-np"></div>
    <div class="np-sheet" role="dialog" aria-modal="true" aria-label="Плеер">
      <div class="np-grabber"></div>
      <div class="np-head">
        <button class="icon-btn" data-action="close-np" title="Свернуть">${icon('close')}</button>
        <div class="np-tabs">
          <button class="np-tab" data-np-tab="lyrics">${icon('lyrics')}<span>Текст</span></button>
          <button class="np-tab" data-np-tab="eq">${icon('equalizer')}<span>Эквалайзер</span></button>
          <button class="np-tab" data-np-tab="queue">${icon('queue')}<span>Очередь</span></button>
        </div>
        <div class="np-head-spacer"></div>
      </div>
      <div class="np-body">
        <div class="np-side" id="np-side"></div>
        <div class="np-panel" id="np-panel"></div>
      </div>
      <div class="np-transport">
        <div class="np-seek-line">
          <span class="time" id="np-cur-time">0:00</span>
          <div class="np-seek-bar">
            <i class="np-seek-buffer" id="np-seek-buffer"></i>
            <i class="np-seek-fill" id="np-seek-fill"></i>
            <input id="np-seek" type="range" min="0" max="100" step="0.1" value="0" aria-label="Позиция" />
          </div>
          <span class="time" id="np-total-time">0:00</span>
        </div>
        <div class="np-volume">
          <span class="icon" id="np-volume-icon">${icon('volumeUp')}</span>
          <input id="np-volume" type="range" min="0" max="100" value="${player.volumePercent}" aria-label="Громкость" />
        </div>
      </div>
    </div>
  </div>

  <div id="auth-screen" class="auth-screen" hidden>
    <div class="auth-card">
      <div class="auth-brand">
        <span class="brand-mark">${icon('wave')}</span>
        <span class="brand-name">Rustream</span>
      </div>
      <div id="auth-login-view">
        <h1>Вход в аккаунт</h1>
        <p class="muted">Музыка, избранное, плейлисты и статистика — у каждого свои.</p>
        <form id="login-form" autocomplete="on">
          <label class="field">
            <span>Имя пользователя</span>
            <input class="input" id="login-username" name="username" autocomplete="username" required />
          </label>
          <label class="field">
            <span>Пароль</span>
            <span class="input-wrap">
              <input class="input" id="login-password" name="password" type="password" autocomplete="current-password" required />
              <button class="reveal-btn" type="button" data-action="toggle-password" data-target="login-password" aria-label="Показать пароль">${icon('eye')}</button>
            </span>
          </label>
          <button class="btn primary full" type="submit" id="login-submit">${icon('wave')} Войти</button>
          <p class="auth-error" id="login-error" role="alert"></p>
        </form>
        <button class="text-link auth-switch" type="button" id="auth-toggle-register">${icon('ticket')} У меня есть приглашение</button>
        <p class="auth-hint">Первый запуск: <code>admin</code> / <code>admin</code>. Смените пароль в профиле.</p>
      </div>

      <div id="auth-register-view" hidden>
        <h1>Создать аккаунт</h1>
        <p class="muted" id="register-invite-hint">Вставьте код приглашения от администратора.</p>
        <form id="register-form" autocomplete="on" novalidate>
          <label class="field">
            <span>Код приглашения <span class="req" aria-hidden="true">*</span></span>
            <input class="input" id="register-invite" autocomplete="off" autocapitalize="none" spellcheck="false" required aria-describedby="register-invite-error" />
            <small class="field-error" id="register-invite-error" role="alert"></small>
          </label>
          <label class="field">
            <span>Имя пользователя <span class="req" aria-hidden="true">*</span></span>
            <input class="input" id="register-username" autocomplete="username" autocapitalize="none" spellcheck="false" minlength="3" maxlength="32" required aria-describedby="register-username-error" />
            <small class="field-error" id="register-username-error" role="alert"></small>
          </label>
          <label class="field">
            <span>Как вас зовут</span>
            <input class="input" id="register-display" placeholder="Необязательно" />
          </label>
          <label class="field">
            <span>Пароль <span class="req" aria-hidden="true">*</span></span>
            <span class="input-wrap">
              <input class="input" id="register-password" type="password" autocomplete="new-password" minlength="6" required aria-describedby="register-password-error" />
              <button class="reveal-btn" type="button" data-action="toggle-password" data-target="register-password" aria-label="Показать пароль">${icon('eye')}</button>
            </span>
            <small class="field-error" id="register-password-error" role="alert"></small>
          </label>
          <button class="btn primary full" type="submit" id="register-submit">${icon('sparkle')} Зарегистрироваться</button>
          <p class="auth-error" id="register-error" role="alert"></p>
        </form>
        <button class="text-link auth-switch" type="button" id="auth-toggle-login">${icon('back')} У меня уже есть аккаунт</button>
      </div>
    </div>
  </div>

  <div id="modal-root"></div>
  <div id="toast" class="toast" role="status" aria-live="polite"></div>
`;

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

const $ = (selector, scope = document) => scope.querySelector(selector);
const $$ = (selector, scope = document) => [...scope.querySelectorAll(selector)];

function esc(value) {
  return String(value ?? '')
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;')
    .replace(/'/g, '&#39;');
}

function initials(name) {
  const parts = String(name || '?')
    .trim()
    .split(/\s+/)
    .filter(Boolean);
  if (!parts.length) return '?';
  if (parts.length === 1) return parts[0].slice(0, 2).toUpperCase();
  return (parts[0][0] + parts[1][0]).toUpperCase();
}

function displayName() {
  return state.me?.displayName || state.me?.username || 'Аккаунт';
}

function isAuthError(error) {
  return error?.status === 401;
}

function handleAuthError(error) {
  if (isAuthError(error)) {
    showLogin();
    return true;
  }
  return false;
}

function coverHtml(id, { size = 400, alt = '', className = '' } = {}) {
  return `<span class="cover ${className}">
    <span class="cover-fallback">${icon('music')}</span>
    ${id ? `<img src="${api.coverUrl(id, size)}" alt="${esc(alt)}" loading="lazy" decoding="async" />` : ''}
  </span>`;
}

function artistCoverHtml(artist, opts = {}) {
  if (artist.id === 'ytm') {
    return `<span class="cover"><span class="cover-fallback">${icon('ytm')}</span></span>`;
  }
  return coverHtml(artist.coverArt || artist.id, opts);
}

function toast(message, kind = 'info') {
  const el = $('#toast');
  el.textContent = message;
  el.className = `toast show ${kind}`;
  clearTimeout(toast._timer);
  toast._timer = setTimeout(() => {
    el.className = 'toast';
  }, kind === 'error' ? 6000 : 3200);
}

function showLoading() {
  state.ytmPage = null;
  $('#view').innerHTML = `
    <div class="page">
      <div class="skeleton skeleton-title"></div>
      <div class="grid cards">
        ${Array.from({ length: 8 })
          .map(
            () => `<div class="card skeleton-card">
              <div class="skeleton skeleton-cover"></div>
              <div class="skeleton skeleton-line"></div>
              <div class="skeleton skeleton-line short"></div>
            </div>`,
          )
          .join('')}
      </div>
    </div>`;
}

function showError(message) {
  $('#view').innerHTML = `
    <div class="page">
      <div class="empty-state">
        <span class="empty-icon">${icon('wave')}</span>
        <h2>Что-то пошло не так</h2>
        <p>${esc(message)}</p>
        <button class="btn tonal" data-action="reload">Попробовать снова</button>
      </div>
    </div>`;
}

function pageHeader(title, subtitle, { actions = '', eyebrow = '' } = {}) {
  return `<header class="page-head">
    <div>
      ${eyebrow ? `<div class="eyebrow">${esc(eyebrow)}</div>` : ''}
      <h1>${esc(title)}</h1>
      ${subtitle ? `<p class="muted">${subtitle}</p>` : ''}
    </div>
    ${actions ? `<div class="page-actions">${actions}</div>` : ''}
  </header>`;
}

function albumCard(album) {
  return `<article class="card" data-action="open" data-href="#/album/${album.id}" tabindex="0">
    <div class="card-cover">${coverHtml(album.coverArt || album.id, { alt: album.name })}</div>
    <div class="card-body">
      <div class="card-title">${esc(album.name)}</div>
      <div class="card-sub">${esc(album.artist || 'Неизвестный артист')}${album.year ? ` · ${album.year}` : ''}</div>
    </div>
    <button class="card-play" data-action="play-album" data-id="${album.id}" title="Слушать альбом">${icon('play')}</button>
  </article>`;
}

function artistCard(artist) {
  return `<article class="card artist-card" data-action="open" data-href="#/artist/${artist.id}" tabindex="0">
    <div class="card-cover round">${artistCoverHtml(artist, { alt: artist.name })}</div>
    <div class="card-body">
      <div class="card-title">${esc(artist.name)}</div>
      <div class="card-sub">${artist.albumCount ?? 0} ${plural(artist.albumCount ?? 0, 'альбом', 'альбома', 'альбомов')}</div>
    </div>
  </article>`;
}

function plural(n, one, few, many) {
  const mod10 = n % 10;
  const mod100 = n % 100;
  if (mod10 === 1 && mod100 !== 11) return one;
  if (mod10 >= 2 && mod10 <= 4 && (mod100 < 12 || mod100 > 14)) return few;
  return many;
}

/** Метка источника: YouTube-треки видно сразу, локальные — по формату. */
function isYtmTrack(track) {
  return track?.source === 'ytm' || String(track?.id || '').startsWith('ytm-');
}

function sourceBadge(track) {
  if (isYtmTrack(track)) {
    return `<span class="track-badge ytm" title="Источник: YouTube Music">YT</span>`;
  }
  return `<span class="track-badge">${esc((track?.suffix || 'flac').toUpperCase())}</span>`;
}

function trackRow(track, index, { showAlbum = true, showCover = false, playlistId = null, rowAction = 'play-row', rowList = null } = {}) {
  const isPlaying = player.track?.id === track.id;
  const liked = state.favorites.has(track.id);
  const number = track.track && track.track > 0 ? track.track : index + 1;
  return `<div class="track-row ${isPlaying ? 'playing' : ''} ${showCover ? 'has-cover' : ''}" data-action="${rowAction}" data-index="${index}" data-track-id="${esc(track.id)}" ${rowList ? `data-list="${rowList}"` : ''} tabindex="0">
    <div class="track-index">
      <span class="track-num">${number}</span>
      <span class="track-eq"><i></i><i></i><i></i></span>
    </div>
    ${showCover ? `<span class="track-cover">${coverHtml(track.coverArt || track.albumId, { size: 80 })}</span>` : ''}
    <div class="track-main">
      <div class="track-title">${esc(track.title)}</div>
      <div class="track-sub">${esc(track.artist || '')}${showAlbum && track.album ? ` · ${esc(track.album)}` : ''}</div>
    </div>
    ${sourceBadge(track)}
    <span class="track-duration">${formatTime(track.duration)}</span>
    <button class="icon-btn row-btn like ${liked ? 'active' : ''}" data-action="like" data-id="${track.id}" title="В избранное">${icon(liked ? 'heart' : 'heartOutline')}</button>
    <button class="icon-btn row-btn dislike ${state.dislikes.has(track.id) ? 'active' : ''}" data-action="dislike" data-id="${track.id}" title="Не нравится">${icon(state.dislikes.has(track.id) ? 'thumbDown' : 'thumbDownOutline')}</button>
    ${
      playlistId
        ? `<button class="icon-btn row-btn" data-action="remove-from-playlist" data-playlist="${playlistId}" data-index="${index}" title="Убрать из плейлиста">${icon('delete')}</button>`
        : `<button class="icon-btn row-btn" data-action="add-to-playlist" data-id="${track.id}" title="Добавить в плейлист">${icon('add')}</button>`
    }
  </div>`;
}

function trackList(tracks, options = {}) {
  if (!tracks.length) {
    return `<div class="empty-inline">Треков пока нет</div>`;
  }
  return `<div class="track-list">${tracks.map((track, index) => trackRow(track, index, options)).join('')}</div>`;
}

// ---------------------------------------------------------------------------
// Navigation
// ---------------------------------------------------------------------------

const HOME_HASH = '#/home';
const DEFAULT_TITLE = 'Rustream — твоя музыка';

function parseRoute() {
  const raw = location.hash.replace(/^#/, '') || '/home';
  const [path, queryString = ''] = raw.split('?');
  const parts = path.split('/').filter(Boolean);
  return { parts, params: new URLSearchParams(queryString) };
}

// Detail pages highlight the section they belong to.
const NAV_ALIAS = { artist: 'artists', album: 'albums', playlist: 'playlists' };
// Everything the mobile "Медиатека" tab covers.
const LIBRARY_SECTIONS = new Set([
  'library',
  'artists',
  'albums',
  'tracks',
  'playlists',
  'favorites',
  'stats',
]);

const ROUTE_ALIASES = { index: 'home', yt: 'ytm', favourite: 'favorites', song: 'tracks' };

const SECTION_TITLES = {
  home: 'Главная',
  live: 'Live',
  search: 'Поиск',
  library: 'Медиатека',
  artists: 'Артисты',
  albums: 'Альбомы',
  tracks: 'Треки',
  playlists: 'Плейлисты',
  favorites: 'Избранное',
  stats: 'Статистика',
  profile: 'Профиль',
  ytm: 'YouTube Music',
};

const SIMPLE_ROUTES = {
  home: renderHome,
  live: renderLive,
  stats: renderStats,
  artists: renderArtists,
  albums: renderAlbums,
  tracks: renderTracks,
  playlists: renderPlaylists,
  favorites: renderFavorites,
  library: renderLibrary,
  profile: renderProfile,
  ytm: renderYtm,
};

const DETAIL_ROUTES = { artist: renderArtist, album: renderAlbum, playlist: renderPlaylist };

const DETAIL_TITLES = { artist: 'Артист', album: 'Альбом', playlist: 'Плейлист' };

function replaceHash(hash) {
  if (location.hash === hash) return;
  history.replaceState(null, '', hash);
}

function setActiveNav(section) {
  const active = NAV_ALIAS[section] || section;
  $$('.nav-item').forEach((item) => {
    item.classList.toggle('active', item.dataset.nav === active);
  });
  $$('.tab-item').forEach((item) => {
    const tab = item.dataset.tab;
    const on =
      tab === active ||
      (tab === 'library' && LIBRARY_SECTIONS.has(active)) ||
      (tab === 'search' && active === 'search');
    item.classList.toggle('active', on);
  });
}

function setDocumentTitle(section) {
  const title = DETAIL_TITLES[section] || SECTION_TITLES[section];
  document.title = title ? `${title} — Rustream` : DEFAULT_TITLE;
}

function renderNotFound(message = '') {
  setActiveNav('');
  document.title = `Страница не найдена — Rustream`;
  $('#view').innerHTML = `
    <div class="page">
      <div class="empty-state notfound">
        <span class="empty-icon">${icon('search')}</span>
        <div class="eyebrow">404</div>
        <h2>Такой страницы нет</h2>
        <p>${esc(message || 'Возможно, ссылка устарела или в адресе опечатка.')}</p>
        <div class="notfound-links">
          <a class="btn primary" href="${HOME_HASH}">${icon('home')} На главную</a>
          <a class="btn tonal" href="#/library">${icon('album')} Медиатека</a>
          <a class="btn glass" href="#/search">${icon('search')} Поиск</a>
        </div>
      </div>
    </div>`;
}

async function route() {
  const { parts, params } = parseRoute();
  let section = parts[0] || 'home';

  if (ROUTE_ALIASES[section]) {
    section = ROUTE_ALIASES[section];
    replaceHash(`#/${section}`);
  }

  if (section === 'register') {
    if (state.me) {
      replaceHash(HOME_HASH);
      section = 'home';
    } else {
      document.title = 'Регистрация — Rustream';
      showRegister(params.get('invite') || '');
      return;
    }
  }

  if (section === 'login') {
    if (state.me) {
      replaceHash(HOME_HASH);
      section = 'home';
    } else {
      document.title = 'Вход — Rustream';
      showLogin();
      return;
    }
  }

  if (!state.me) {
    showLogin();
    return;
  }

  if (parts.length > 2 || (DETAIL_ROUTES[section] && !parts[1])) {
    renderNotFound(parts.length > 2 ? 'Лишние части в адресе страницы.' : 'В ссылке не указан идентификатор.');
    return;
  }

  const seq = ++state.renderSeq;
  setActiveNav(section);
  setDocumentTitle(section);
  $('#view').scrollTop = 0;

  try {
    if (SIMPLE_ROUTES[section]) await SIMPLE_ROUTES[section](seq, params);
    else if (section === 'search') await renderSearch(seq, params.get('q') || '');
    else if (DETAIL_ROUTES[section]) await DETAIL_ROUTES[section](seq, parts[1]);
    else renderNotFound(`Раздел «${section}» не существует.`);
  } catch (error) {
    console.error(error);
    if (handleAuthError(error)) return;
    if (seq === state.renderSeq) showError(error.message || 'Ошибка загрузки');
  }
}

// ---------------------------------------------------------------------------
// Data loaders
// ---------------------------------------------------------------------------

async function loadStats() {
  if (!cache.stats) cache.stats = await api.getStats();
  return cache.stats;
}

async function loadArtists() {
  if (!cache.artists) cache.artists = await api.getArtists();
  return cache.artists;
}

async function loadAlbums() {
  if (!cache.albums) cache.albums = await api.getAlbums('alphabeticalByArtist', 500);
  return cache.albums;
}

async function loadAllTracks() {
  if (!cache.tracks) {
    const tracks = await api.getRandomSongs(500);
    tracks.sort((a, b) =>
      `${a.artist} ${a.album} ${String(a.track).padStart(3, '0')}`.localeCompare(
        `${b.artist} ${b.album} ${String(b.track).padStart(3, '0')}`,
        'ru',
      ),
    );
    cache.tracks = tracks;
  }
  return cache.tracks;
}

async function loadFavorites() {
  if (!cache.favorites) cache.favorites = await api.getStarred();
  state.favorites = new Set((cache.favorites.song || []).map((s) => s.id));
  state.favoriteAlbums = new Set((cache.favorites.album || []).map((a) => a.id));
  if (!cache.ratings) {
    try {
      cache.ratings = await api.getRatings();
    } catch {
      cache.ratings = { liked: [], disliked: [] };
    }
  }
  state.dislikes = new Set((cache.ratings.disliked || []).filter((id) => !state.favorites.has(id)));
  return cache.favorites;
}

async function loadMeStats() {
  if (!cache.meStats) cache.meStats = await api.getMeStats();
  state.meStats = cache.meStats;
  return cache.meStats;
}

async function loadLiveMixes() {
  if (!cache.liveMixes) cache.liveMixes = await api.getMixes();
  state.liveMixes = cache.liveMixes;
  return cache.liveMixes;
}

async function refreshLibrary() {
  cache.artists = null;
  cache.albums = null;
  cache.tracks = null;
  cache.stats = null;
  cache.recent = null;
  cache.meStats = null;
  cache.liveMixes = null;
  toast('Библиотека обновлена');
  route();
}

// ---------------------------------------------------------------------------
// Views
// ---------------------------------------------------------------------------

async function renderHome(seq) {
  showLoading();
  const [meStats, recent, artists, tracks] = await Promise.all([
    loadMeStats(),
    cache.recent ? Promise.resolve(cache.recent) : api.getAlbums('newest', 12),
    loadArtists(),
    loadAllTracks(),
  ]);
  if (seq !== state.renderSeq) return;
  cache.recent = recent;

  const ytmStatus = state.ytmStatus || (await api.getYtmStatus().catch(() => null));
  state.ytmStatus = ytmStatus;
  let ytmRecent = [];
  if (ytmStatus?.connected) {
    ytmRecent = await api.ytmHistory(10).catch(() => []);
  }
  if (seq !== state.renderSeq) return;

  // «Быстрый выбор»: несколько треков из библиотеки, как Quick picks в SimpMusic.
  const quick = [...tracks].sort(() => Math.random() - 0.5).slice(0, 6);
  const recentlyPlayed = (meStats.recent || []).slice(0, 6);

  state.lists = { ...(state.lists || {}), quick, recent: recentlyPlayed };
  state.ytmLists = { ...(state.ytmLists || {}), history: ytmRecent };
  state.currentTracks = tracks;

  const current = player.track;
  const continueQueue = player.queue.length ? player.queue : null;

  $('#view').innerHTML = `
    <div class="page home quick-home">
      <header class="page-head home-head">
        <div>
          <span class="eyebrow"><span class="live-dot"></span>${esc(greetingForNow())}, ${esc(displayName())}</span>
          <h1>Что послушаем?</h1>
        </div>
        <div class="head-actions">
          <button class="btn primary" data-action="play-all">${icon('play')} Слушать всё</button>
          <button class="btn glass" data-action="shuffle-all">${icon('shuffle')} Перемешать</button>
        </div>
      </header>

      ${
        current
          ? `<section class="continue-card">
              <span class="continue-cover">${coverHtml(current.coverArt || current.albumId, { size: 120, alt: current.title })}</span>
              <span class="continue-main">
                <span class="eyebrow">Продолжить слушать</span>
                <strong>${esc(current.title)}</strong>
                <small>${esc(current.artist || '')}${continueQueue ? ` · ${player.index + 1} из ${player.queue.length}` : ''}</small>
              </span>
              <button class="btn primary" data-action="toggle">${icon(player.paused ? 'play' : 'pause')} ${player.paused ? 'Продолжить' : 'Пауза'}</button>
              <a class="btn ghost" href="#/live">${icon('queue')} Очередь</a>
            </section>`
          : ''
      }

      ${
        quick.length
          ? `<section class="section">
              <div class="section-head">
                <div>
                  <h2>Быстрый выбор</h2>
                  <p class="muted">Случайные треки из вашей библиотеки</p>
                </div>
                <button class="text-link" data-action="shuffle-library">Перемешать всё ${icon('next')}</button>
              </div>
              ${trackList(quick, { showCover: true, rowAction: 'play-list-row', rowList: 'quick' })}
            </section>`
          : ''
      }

      ${
        recentlyPlayed.length
          ? `<section class="section">
              <div class="section-head">
                <div>
                  <h2>Недавно слушали</h2>
                  <p class="muted">Продолжите с любого места</p>
                </div>
                <a class="text-link" href="#/stats">История ${icon('next')}</a>
              </div>
              ${trackList(recentlyPlayed, { showCover: true, rowAction: 'play-list-row', rowList: 'recent' })}
            </section>`
          : ''
      }

      <section class="section">
        <div class="section-head">
          <div>
            <h2>Недавно добавленные</h2>
            <p class="muted">Свежие поступления в библиотеке</p>
          </div>
          <a class="text-link" href="#/albums">Все альбомы ${icon('next')}</a>
        </div>
        <div class="grid cards">${recent.slice(0, 8).map(albumCard).join('')}</div>
      </section>

      ${
        ytmRecent.length
          ? `<section class="section">
              <div class="section-head">
                <div>
                  <h2>Из YouTube Music</h2>
                  <p class="muted">Внешний источник — помечено меткой <span class="track-badge ytm inline">YT</span></p>
                </div>
                <a class="text-link" href="#/ytm">Открыть YouTube ${icon('next')}</a>
              </div>
              ${trackList(ytmRecent.slice(0, 6), { showCover: true, rowAction: 'play-ytm-row', rowList: 'history' })}
            </section>`
          : ''
      }

      <section class="section">
        <div class="section-head">
          <div>
            <h2>Любимые артисты</h2>
            <p class="muted">${meStats.topArtists?.[0] ? `Чаще всего вы слушаете ${esc(meStats.topArtists[0].name)}` : 'Начните слушать — и здесь появятся ваши артисты'}</p>
          </div>
          <a class="text-link" href="#/artists">Все артисты ${icon('next')}</a>
        </div>
        <div class="grid cards artists-row">${artists.slice(0, 8).map(artistCard).join('')}</div>
      </section>

      <section class="section home-cta">
        <div class="cta-panel">
          <div>
            <div class="eyebrow">${icon('chart')} Ваша статистика</div>
            <h2>${meStats.plays || 0} ${plural(meStats.plays || 0, 'прослушивание', 'прослушивания', 'прослушиваний')}</h2>
            <p class="muted">Часы, любимые артисты, лайки и дизлайки — на отдельной странице.</p>
          </div>
          <a class="btn glass" href="#/stats">${icon('chart')} Открыть статистику</a>
        </div>
      </section>
    </div>`;
}

function greetingForNow() {
  const hour = new Date().getHours();
  if (hour < 6) return 'Доброй ночи';
  if (hour < 12) return 'Доброе утро';
  if (hour < 18) return 'Добрый день';
  return 'Добрый вечер';
}

async function renderLive(seq) {
  showLoading();
  const [mixes, meStats] = await Promise.all([loadLiveMixes(), loadMeStats()]);
  if (seq !== state.renderSeq) return;

  $('#view').innerHTML = `
    <div class="page live-page">
      ${pageHeader('Live', 'Персональный поток: избранное, любимые артисты и новые находки', {
        eyebrow: 'Автоматический эфир',
        actions: `<button class="btn primary" data-action="start-live">${icon('radio')} ${state.liveMode ? 'Перезапустить' : 'Включить Live'}</button>`,
      })}

      <section class="live-hero">
        <div>
          <div class="eyebrow"><span class="live-dot"></span>${state.liveMode ? 'Эфир идёт' : 'Готов к запуску'}</div>
          <h2>${state.liveMode ? 'Поток подбирает следующий трек' : 'Очередь, которая слушает вас'}</h2>
          <p class="muted">
            ${meStats.plays
              ? `Учтено ${meStats.plays} прослушиваний. Чем больше слушаете, тем точнее подбор.`
              : 'Пока нет истории — начните с избранного и любимых артистов.'}
          </p>
          <div class="live-tags">
            <span class="chip">Избранное</span>
            <span class="chip">Любимые артисты</span>
            <span class="chip">Редкие треки</span>
            <span class="chip">Без повторов</span>
          </div>
        </div>
        <div class="live-wave" aria-hidden="true">
          ${Array.from({ length: 24 })
            .map((_, index) => `<i style="--i:${index}"></i>`)
            .join('')}
        </div>
      </section>

      <section class="section">
        <div class="section-head">
          <div>
            <h2>Готовые миксы</h2>
            <p class="muted">Базовые подборки на основе вашей библиотеки</p>
          </div>
        </div>
        <div class="mix-grid">
          ${mixes
            .map(
              (mix, index) => `<article class="mix-card ${mix.tracks?.length ? '' : 'empty'}" data-action="play-mix" data-index="${index}" tabindex="0">
                <div class="mix-icon">${icon(index === 0 ? 'heart' : index === 1 ? 'album' : 'radio')}</div>
                <div class="mix-body">
                  <h3>${esc(mix.title)}</h3>
                  <p>${esc(mix.subtitle)}</p>
                  <span class="muted">${mix.tracks?.length || 0} ${plural(mix.tracks?.length || 0, 'трек', 'трека', 'треков')}</span>
                </div>
                <span class="mix-play">${icon('play')}</span>
              </article>`,
            )
            .join('')}
        </div>
      </section>

    </div>`;
}

async function renderStats(seq) {
  showLoading();
  const meStats = await api.getMeStats().catch(() => state.meStats || {});
  if (seq !== state.renderSeq) return;
  state.meStats = meStats;
  cache.meStats = meStats;

  const hours = ((meStats.listenedMs || 0) / 3600000).toFixed(1);
  const minutes = Math.round((meStats.listenedMs || 0) / 60000);
  const maxDay = Math.max(1, ...(meStats.byDay || []).map((day) => day.ms));
  const recent = meStats.recent || [];
  state.currentTracks = recent;
  const recentDays = [...(meStats.byDay || [])].slice(-14);
  const likes = meStats.likes || 0;
  const dislikes = meStats.dislikes || 0;

  $('#view').innerHTML = `
    <div class="page stats-page">
      ${pageHeader('Статистика', 'Только ваш аккаунт: время, артисты, жанры и оценки', {
        eyebrow: 'Личные данные',
        actions: `<a class="btn glass" href="#/favorites">${icon('heart')} Избранное</a>`,
      })}

      <section class="stat-cards">
        <div class="stat-card"><span class="stat-icon">${icon('clock')}</span><strong>${hours} ч</strong><span>${minutes} минут музыки</span></div>
        <div class="stat-card"><span class="stat-icon">${icon('play')}</span><strong>${meStats.plays || 0}</strong><span>прослушиваний</span></div>
        <div class="stat-card"><span class="stat-icon like">${icon('heart')}</span><strong>${likes}</strong><span>лайков</span></div>
        <div class="stat-card"><span class="stat-icon dislike">${icon('thumbDown')}</span><strong>${dislikes}</strong><span>дизлайков</span></div>
      </section>

      <section class="section stats-grid">
        <div class="stats-panel">
          <div class="section-head"><h2>Последние 14 дней</h2><span class="muted">${hours} ч всего</span></div>
          ${
            recentDays.length
              ? `<div class="day-chart">${recentDays
                  .map((day) => {
                    const date = new Date(`${day.day}T00:00:00`);
                    const label = date.toLocaleDateString('ru-RU', { day: '2-digit', month: '2-digit' });
                    const height = Math.max(4, Math.round((day.ms / maxDay) * 100));
                    return `<div class="day-col" title="${label}: ${Math.round(day.ms / 60000)} мин">
                      <span class="day-bar" style="height:${height}%"></span>
                      <span class="day-label">${label}</span>
                    </div>`;
                  })
                  .join('')}</div>`
              : `<div class="empty-inline">Пока нет прослушиваний за две недели.</div>`
          }
        </div>
        <div class="stats-panel">
          <div class="section-head"><h2>Жанры</h2></div>
          ${
            meStats.topGenres?.length
              ? `<div class="genre-list">${meStats.topGenres
                  .map(
                    (genre) => `<div class="genre-row">
                      <span class="genre-name">${esc(genre.name)}</span>
                      <span class="genre-bar"><i style="width:${Math.min(100, (genre.plays / (meStats.topGenres[0]?.plays || 1)) * 100)}%"></i></span>
                      <span class="genre-plays">${genre.plays}</span>
                    </div>`,
                  )
                  .join('')}</div>`
              : `<div class="empty-inline">Жанры появятся после прослушиваний.</div>`
          }
        </div>
      </section>

      <section class="section stats-grid">
        <div class="stats-panel">
          <div class="section-head"><h2>Любимые артисты</h2></div>
          ${
            meStats.topArtists?.length
              ? `<div class="rank-list">${meStats.topArtists
                  .map(
                    (artist, index) => `<div class="rank-row">
                      <span class="rank-num">${index + 1}</span>
                      <span class="rank-main"><strong>${esc(artist.name)}</strong><small>${artist.plays} ${plural(artist.plays, 'прослушивание', 'прослушивания', 'прослушиваний')}</small></span>
                    </div>`,
                  )
                  .join('')}</div>`
              : `<div class="empty-inline">Пока нет данных.</div>`
          }
        </div>
        <div class="stats-panel">
          <div class="section-head"><h2>Топ треков</h2></div>
          ${
            meStats.topTracks?.length
              ? `<div class="rank-list">${meStats.topTracks
                  .slice(0, 10)
                  .map(
                    (track, index) => `<div class="rank-row">
                      <span class="rank-num">${index + 1}</span>
                      <span class="rank-main"><strong>${esc(track.title)}</strong><small>${esc(track.artist)}</small></span>
                      <span class="rank-plays">${track.plays} ×</span>
                    </div>`,
                  )
                  .join('')}</div>`
              : `<div class="empty-inline">Пока нет данных.</div>`
          }
        </div>
      </section>

      <section class="section">
        <div class="section-head">
          <div><h2>Недавние треки</h2><p class="muted">Можно продолжить с любого места</p></div>
        </div>
        ${recent.length ? trackList(recent, { showCover: true }) : '<div class="empty-inline">История пока пуста.</div>'}
      </section>
    </div>`;
}

async function renderArtists(seq) {
  showLoading();
  const artists = await loadArtists();
  if (seq !== state.renderSeq) return;
  state.currentTracks = [];
  $('#view').innerHTML = `
    <div class="page">
      ${pageHeader('Артисты', `${artists.length} ${plural(artists.length, 'артист', 'артиста', 'артистов')} в библиотеке`, {
        actions: `<button class="btn glass" data-action="shuffle-library">${icon('shuffle')} Перемешать всё</button>`,
        eyebrow: 'Коллекция',
      })}
      <div class="grid cards">${artists.map(artistCard).join('')}</div>
    </div>`;
}

async function renderArtist(seq, id) {
  showLoading();
  const data = await api.getArtist(id);
  if (seq !== state.renderSeq) return;
  const artist = data.artist;
  const albums = artist.album || [];
  state.currentTracks = [];

  $('#view').innerHTML = `
    <div class="page">
      <a class="back-link" href="#/artists">${icon('back')} Все артисты</a>
      <section class="collection-head">
        <div class="collection-art round">${artistCoverHtml(artist, { size: 600, alt: artist.name })}</div>
        <div class="collection-info">
          <div class="eyebrow">Артист</div>
          <h1>${esc(artist.name)}</h1>
          <p class="muted">${albums.length} ${plural(albums.length, 'альбом', 'альбома', 'альбомов')}</p>
          <div class="hero-actions">
            <button class="btn primary" data-action="play-artist" data-id="${artist.id}">${icon('play')} Слушать</button>
            <button class="btn glass" data-action="shuffle-artist" data-id="${artist.id}">${icon('shuffle')} Перемешать</button>
          </div>
        </div>
      </section>
      <section class="section">
        <div class="section-head"><h2>Альбомы</h2></div>
        <div class="grid cards">${albums.map(albumCard).join('')}</div>
      </section>
    </div>`;
}

async function renderAlbums(seq) {
  showLoading();
  const albums = await loadAlbums();
  if (seq !== state.renderSeq) return;
  state.currentTracks = [];
  $('#view').innerHTML = `
    <div class="page">
      ${pageHeader('Альбомы', `${albums.length} ${plural(albums.length, 'альбом', 'альбома', 'альбомов')}`, {
        eyebrow: 'Коллекция',
      })}
      <div class="grid cards">${albums.map(albumCard).join('')}</div>
    </div>`;
}

async function renderAlbum(seq, id) {
  showLoading();
  const data = await api.getAlbum(id);
  if (seq !== state.renderSeq) return;
  const album = data.album;
  const songs = album.song || [];
  state.currentTracks = songs;

  $('#view').innerHTML = `
    <div class="page">
      <a class="back-link" href="#/albums">${icon('back')} Все альбомы</a>
      <section class="collection-head album-head">
        <div class="collection-art">${coverHtml(album.coverArt || album.id, { size: 800, alt: album.name })}</div>
        <div class="collection-info">
          <div class="eyebrow">${album.year ? `Альбом · ${album.year}` : 'Альбом'}</div>
          <h1>${esc(album.name)}</h1>
          <p class="muted">
            <a class="inline-link" href="#/artist/${album.artistId}">${esc(album.artist)}</a>
            · ${songs.length} ${plural(songs.length, 'трек', 'трека', 'треков')}
            · ${formatDurationLong(album.duration * 1000 || 0)}
          </p>
          <div class="hero-actions">
            <button class="btn primary" data-action="play-all">${icon('play')} Слушать</button>
            <button class="btn glass" data-action="shuffle-all">${icon('shuffle')} Перемешать</button>
          </div>
        </div>
      </section>
      <section class="section">
        ${trackList(songs, { showAlbum: false })}
      </section>
    </div>`;
}

async function renderTracks(seq) {
  showLoading();
  const tracks = await loadAllTracks();
  if (seq !== state.renderSeq) return;
  state.currentTracks = tracks;
  $('#view').innerHTML = `
    <div class="page">
      ${pageHeader('Треки', `${tracks.length} ${plural(tracks.length, 'трек', 'трека', 'треков')}`, {
        eyebrow: 'Библиотека',
        actions: `<button class="btn primary" data-action="play-all">${icon('play')} Слушать</button>
                  <button class="btn glass" data-action="shuffle-all">${icon('shuffle')} Перемешать</button>`,
      })}
      ${trackList(tracks, { showCover: true })}
    </div>`;
}

async function renderPlaylists(seq) {
  showLoading();
  const playlists = await api.getPlaylists();
  if (seq !== state.renderSeq) return;
  cache.playlists = playlists;
  state.currentTracks = [];

  $('#view').innerHTML = `
    <div class="page">
      ${pageHeader('Плейлисты', `${playlists.length} ${plural(playlists.length, 'плейлист', 'плейлиста', 'плейлистов')}`, {
        eyebrow: 'Моя музыка',
        actions: `<button class="btn primary" data-action="new-playlist">${icon('add')} Новый плейлист</button>`,
      })}
      ${
        playlists.length
          ? `<div class="grid cards">${playlists.map(playlistCard).join('')}</div>`
          : `<div class="empty-state"><span class="empty-icon">${icon('playlist')}</span><h2>Плейлистов пока нет</h2><p>Соберите подборку из любимых треков.</p><button class="btn primary" data-action="new-playlist">${icon('add')} Создать</button></div>`
      }
    </div>`;
}

function playlistCard(playlist) {
  return `<article class="card" data-action="open" data-href="#/playlist/${playlist.id}" tabindex="0">
    <div class="card-cover">${coverHtml(playlist.coverArt || playlist.id, { alt: playlist.name })}</div>
    <div class="card-body">
      <div class="card-title">${esc(playlist.name)}</div>
      <div class="card-sub">${playlist.songCount ?? 0} ${plural(playlist.songCount ?? 0, 'трек', 'трека', 'треков')}</div>
    </div>
    <button class="card-play" data-action="open" data-href="#/playlist/${playlist.id}">${icon('play')}</button>
  </article>`;
}

async function renderPlaylist(seq, id) {
  showLoading();
  const playlist = await api.getPlaylist(id);
  if (seq !== state.renderSeq) return;
  const entries = (playlist.entry || []).map((song, index) => ({ ...song, track: index + 1 }));
  state.currentTracks = entries;

  $('#view').innerHTML = `
    <div class="page">
      <a class="back-link" href="#/playlists">${icon('back')} Все плейлисты</a>
      <section class="collection-head album-head">
        <div class="collection-art">${coverHtml(playlist.coverArt || playlist.id, { size: 800, alt: playlist.name })}</div>
        <div class="collection-info">
          <div class="eyebrow">Плейлист</div>
          <h1>${esc(playlist.name)}</h1>
          <p class="muted">${entries.length} ${plural(entries.length, 'трек', 'трека', 'треков')} · ${formatDurationLong((playlist.duration || 0) * 1000)}</p>
          <div class="hero-actions">
            <button class="btn primary" data-action="play-all">${icon('play')} Слушать</button>
            <button class="btn glass" data-action="shuffle-all">${icon('shuffle')} Перемешать</button>
            <button class="btn ghost danger" data-action="delete-playlist" data-id="${playlist.id}">${icon('delete')} Удалить</button>
          </div>
        </div>
      </section>
      <section class="section">
        ${trackList(entries, { showCover: true, playlistId: playlist.id })}
      </section>
    </div>`;
}

async function renderFavorites(seq) {
  showLoading();
  const [favorites, ytmStatus] = await Promise.all([
    loadFavorites(),
    state.ytmStatus || api.getYtmStatus().catch(() => null),
  ]);
  if (seq !== state.renderSeq) return;
  const songs = favorites.song || [];
  state.currentTracks = songs;

  $('#view').innerHTML = `
    <div class="page">
      ${pageHeader('Избранное', `${songs.length} ${plural(songs.length, 'трек', 'трека', 'треков')}`, {
        eyebrow: 'Моя музыка',
        actions: [
          songs.length
            ? `<button class="btn primary" data-action="play-all">${icon('play')} Слушать</button>`
            : '',
          ytmStatus?.connected
            ? `<button class="btn tonal" data-action="ytm-sync-likes">${icon('heartOutline')} Перенести из YouTube</button>`
            : '',
        ]
          .filter(Boolean)
          .join(''),
      })}
      ${
        songs.length
          ? trackList(songs, { showCover: true })
          : `<div class="empty-state"><span class="empty-icon">${icon('heartOutline')}</span><h2>Здесь пока пусто</h2><p>Нажимайте на сердечко у трека, чтобы добавить его в избранное.</p></div>`
      }
      ${
        (favorites.album || []).length
          ? `<section class="section"><div class="section-head"><h2>Любимые альбомы</h2></div>
             <div class="grid cards">${favorites.album.map(albumCard).join('')}</div></section>`
          : ''
      }
    </div>`;
}

const SEARCH_HISTORY_KEY = 'rustream.searches';

function recentSearches() {
  try {
    const list = JSON.parse(localStorage.getItem(SEARCH_HISTORY_KEY));
    return Array.isArray(list) ? list.slice(0, 8) : [];
  } catch {
    return [];
  }
}

function rememberSearch(query) {
  const value = String(query || '').trim();
  if (value.length < 2) return;
  const list = [value, ...recentSearches().filter((item) => item !== value)].slice(0, 8);
  localStorage.setItem(SEARCH_HISTORY_KEY, JSON.stringify(list));
}

function runPageSearch(query) {
  const value = String(query || '').trim();
  if (!value) return;
  rememberSearch(value);
  const target = `#/search?q=${encodeURIComponent(value)}`;
  if (location.hash === target) route();
  else location.hash = target;
}

async function renderSearch(seq, query) {
  const input = $('#search-input');
  if (input.value !== query) input.value = query;

  if (!query.trim()) {
    const recent = recentSearches();
    $('#view').innerHTML = `
      <div class="page search-page">
        <header class="page-head">
          <div>
            <span class="eyebrow">Поиск</span>
            <h1>Что найти?</h1>
          </div>
        </header>

        <form id="page-search-form" class="search-row">
          <label class="searchbox">
            ${icon('search')}
            <input id="page-search-input" type="search" placeholder="Треки, альбомы, артисты…" enterkeyhint="search" autocomplete="off" />
          </label>
          <button class="btn primary" type="submit">${icon('search')} Искать</button>
        </form>

        ${
          recent.length
            ? `<section class="section">
                <div class="section-head"><h2>Недавние запросы</h2><button class="text-link" data-action="clear-searches">Очистить</button></div>
                <div class="chip-row">${recent
                  .map((q) => `<button class="chip-btn" data-action="run-search" data-query="${esc(q)}">${esc(q)}</button>`)
                  .join('')}</div>
              </section>`
            : ''
        }

        <section class="section">
          <div class="section-head"><h2>Популярное</h2></div>
          <div class="chip-row">
            ${['Chiki The Maid', 'Intro', 'Poezd', 'FLAC', 'Аниме', 'Рок', 'Джаз']
              .map((q) => `<button class="chip-btn" data-action="run-search" data-query="${esc(q)}">${esc(q)}</button>`)
              .join('')}
          </div>
        </section>
      </div>`;

    const form = $('#page-search-form');
    const pageInput = $('#page-search-input');
    form?.addEventListener('submit', (event) => {
      event.preventDefault();
      runPageSearch(pageInput.value);
    });
    pageInput?.addEventListener('keydown', (event) => {
      if (event.key === 'Enter') runPageSearch(pageInput.value);
    });
    return;
  }

  showLoading();
  const results = await api.search(query);
  if (seq !== state.renderSeq) return;

  const songs = results.song || [];
  state.currentTracks = songs;

  $('#view').innerHTML = `
    <div class="page">
      ${pageHeader(`Поиск: ${query}`, `Найдено ${songs.length} ${plural(songs.length, 'трек', 'трека', 'треков')}, ${(results.album || []).length} ${plural((results.album || []).length, 'альбом', 'альбома', 'альбомов')}`, {
        eyebrow: 'Результаты',
      })}
      ${(results.artist || []).length ? `<section class="section"><div class="section-head"><h2>Артисты</h2></div><div class="grid cards">${results.artist.map(artistCard).join('')}</div></section>` : ''}
      ${(results.album || []).length ? `<section class="section"><div class="section-head"><h2>Альбомы</h2></div><div class="grid cards">${results.album.map(albumCard).join('')}</div></section>` : ''}
      ${songs.length ? `<section class="section"><div class="section-head"><h2>Треки</h2></div>${trackList(songs, { showCover: true })}</section>` : ''}
      ${!songs.length && !(results.album || []).length && !(results.artist || []).length ? `<div class="empty-state"><span class="empty-icon">${icon('search')}</span><h2>Ничего не найдено</h2><p>Попробуйте другой запрос.</p></div>` : ''}
    </div>`;
}

// ---------------------------------------------------------------------------
// Actions
// ---------------------------------------------------------------------------

async function playAlbumById(id) {
  const data = await api.getAlbum(id);
  const songs = data.album.song || [];
  if (!songs.length) return toast('В альбоме нет треков', 'warn');
  state.currentTracks = songs;
  await player.playTracks(songs, 0);
}

async function playArtistById(id, shuffle = false) {
  toast('Загружаю альбомы…');
  const data = await api.getArtist(id);
  const albums = data.artist.album || [];
  const pages = await Promise.all(albums.map((album) => api.getAlbum(album.id)));
  const songs = pages.flatMap((page) => page.album.song || []);
  if (!songs.length) return toast('У артиста нет треков', 'warn');
  state.currentTracks = songs;
  await player.playTracks(songs, 0, { shuffle });
}

async function setTrackRating(trackId, rating) {
  try {
    await api.setRating(trackId, rating);
    if (rating === 1) {
      state.favorites.add(trackId);
      state.dislikes.delete(trackId);
    } else if (rating === -1) {
      state.favorites.delete(trackId);
      state.dislikes.add(trackId);
    } else {
      state.favorites.delete(trackId);
      state.dislikes.delete(trackId);
    }
    cache.favorites = null;
    cache.ratings = null;

    $$(`[data-action="like"][data-id="${trackId}"]`).forEach((btn) => {
      const liked = state.favorites.has(trackId);
      btn.classList.toggle('active', liked);
      btn.innerHTML = icon(liked ? 'heart' : 'heartOutline');
    });
    $$(`[data-action="dislike"][data-id="${trackId}"]`).forEach((btn) => {
      btn.classList.toggle('active', state.dislikes.has(trackId));
    });
    updatePlayerRating();
    if (location.hash.startsWith('#/favorites')) route();
    if (location.hash.startsWith('#/stats')) route();
  } catch (error) {
    toast(error.message, 'error');
  }
}

async function toggleLike(trackId) {
  const liked = state.favorites.has(trackId);
  await setTrackRating(trackId, liked ? 0 : 1);
  if (player.track && player.track.id === trackId) {
    liveFeedback(player.track, liked ? 'unlike' : 'like');
  }
}

async function toggleDislike(trackId) {
  const disliked = state.dislikes.has(trackId);
  await setTrackRating(trackId, disliked ? 0 : -1);
  if (player.track && player.track.id === trackId) {
    liveFeedback(player.track, disliked ? 'unlike' : 'dislike');
  }
}

function updatePlayerRating() {
  const track = player.track;
  const like = $('#pb-like');
  const dislike = $('#pb-dislike');
  if (like) {
    const liked = track ? state.favorites.has(track.id) : false;
    like.classList.toggle('active', liked);
    like.innerHTML = icon(liked ? 'heart' : 'heartOutline');
  }
  if (dislike) {
    const disliked = track ? state.dislikes.has(track.id) : false;
    dislike.classList.toggle('active', disliked);
    dislike.innerHTML = icon(disliked ? 'thumbDown' : 'thumbDownOutline');
  }
}

// ---------------------------------------------------------------------------
// Playlist modal
// ---------------------------------------------------------------------------

async function openAddToPlaylist(trackId) {
  let playlists = [];
  try {
    playlists = await api.getPlaylists();
  } catch (error) {
    toast(error.message, 'error');
  }

  showModal({
    title: 'Добавить в плейлист',
    body: `
      ${
        playlists.length
          ? `<div class="modal-list">${playlists
              .map(
                (playlist) => `<button class="modal-row" data-modal-action="add" data-playlist="${playlist.id}">
                  <span class="modal-row-ico">${icon('playlist')}</span>
                  <span><strong>${esc(playlist.name)}</strong><small>${playlist.songCount ?? 0} треков</small></span>
                  ${icon('next')}
                </button>`,
              )
              .join('')}</div>`
          : `<p class="muted">Плейлистов пока нет — создайте первый.</p>`
      }
      <div class="modal-new">
        <input class="input" id="new-playlist-name" placeholder="Название нового плейлиста" />
        <button class="btn primary" data-modal-action="create" data-track="${trackId}">${icon('add')} Создать</button>
      </div>`,
    onMount: (modal) => {
      modal.addEventListener('click', async (event) => {
        const row = event.target.closest('[data-modal-action]');
        if (!row) return;
        if (row.dataset.modalAction === 'add') {
          await api.addToPlaylist(row.dataset.playlist, trackId);
          closeModal();
          cache.playlists = null;
          toast('Трек добавлен в плейлист');
        }
        if (row.dataset.modalAction === 'create') {
          const input = $('#new-playlist-name', modal);
          const name = input.value.trim() || 'Мой плейлист';
          await api.createPlaylist(name, [trackId]);
          closeModal();
          cache.playlists = null;
          toast('Плейлист создан');
          if (location.hash.startsWith('#/playlists')) route();
        }
      });
    },
  });
}

async function createPlaylistFlow() {
  showModal({
    title: 'Новый плейлист',
    body: `<input class="input" id="new-playlist-name" placeholder="Например: Вечерний плейлист" autofocus />
           <div class="modal-actions">
             <button class="btn ghost" data-modal-action="cancel">Отмена</button>
             <button class="btn primary" data-modal-action="create">Создать</button>
           </div>`,
    onMount: (modal) => {
      const input = $('#new-playlist-name', modal);
      input.focus();
      modal.addEventListener('click', async (event) => {
        const action = event.target.closest('[data-modal-action]')?.dataset.modalAction;
        if (action === 'cancel') closeModal();
        if (action === 'create') {
          const name = input.value.trim();
          if (!name) return input.focus();
          await api.createPlaylist(name, []);
          closeModal();
          cache.playlists = null;
          toast('Плейлист создан');
          route();
        }
      });
      input.addEventListener('keydown', (event) => {
        if (event.key === 'Enter') $('[data-modal-action="create"]', modal)?.click();
      });
    },
  });
}

function showModal({ title, body, onMount }) {
  const rootEl = $('#modal-root');
  rootEl.innerHTML = `
    <div class="modal-backdrop" data-modal-action="close">
      <div class="modal" role="dialog" aria-modal="true">
        <div class="modal-head"><h3>${esc(title)}</h3><button class="icon-btn" data-modal-action="close">${icon('close')}</button></div>
        <div class="modal-body">${body}</div>
      </div>
    </div>`;
  document.body.classList.add('modal-open');
  const modal = $('.modal', rootEl);
  rootEl.querySelector('.modal-backdrop').addEventListener('click', (event) => {
    if (event.target.dataset.modalAction === 'close') closeModal();
  });
  onMount?.(modal);
}

function closeModal() {
  $('#modal-root').innerHTML = '';
  document.body.classList.remove('modal-open');
}

function openHotkeysModal() {
  const rows = [
    ['Space', 'Играть / пауза'],
    ['N', 'Следующий трек'],
    ['P', 'Предыдущий трек'],
    ['S', 'Перемешать'],
    ['R', 'Повтор: выкл → все → один'],
    ['M', 'Звук вкл / выкл'],
    ['L', 'Лайк текущему треку'],
    ['Shift + ← / →', 'Перемотка на 5 секунд'],
    ['Ctrl + K', 'Поиск'],
    ['Esc', 'Закрыть окно / плеер'],
  ];
  showModal({
    title: 'Горячие клавиши',
    body: `<div class="hotkeys">${rows
      .map(([keys, label]) => `<div class="hotkey-row"><kbd>${keys}</kbd><span>${esc(label)}</span></div>`)
      .join('')}</div>`,
  });
}

// ---------------------------------------------------------------------------
// Now playing panel
// ---------------------------------------------------------------------------

function openNowPlaying(tab = 'lyrics') {
  state.npOpen = true;
  state.npTab = tab;
  const np = $('#np');
  np.hidden = false;
  // Two ways in: an animation frame for the slide-up transition, and a
  // timeout for browsers that throttle rAF in background tabs.
  requestAnimationFrame(() => np.classList.add('open'));
  setTimeout(() => np.classList.add('open'), 80);
  renderNowPlaying();
}

function closeNowPlaying() {
  state.npOpen = false;
  const np = $('#np');
  np.classList.remove('open');
  setTimeout(() => {
    if (!state.npOpen) np.hidden = true;
  }, 260);
}

function setNpTab(tab) {
  state.npTab = tab;
  renderNowPlaying();
}

function renderNowPlaying() {
  if (!state.npOpen) return;
  const track = player.track;
  $$('.np-tab').forEach((tab) => tab.classList.toggle('active', tab.dataset.npTab === state.npTab));
  // На телефоне обложка во весь экран оставляет очередь без места, поэтому
  // для «Очереди» и «Эквалайзера» шапка сжимается до строки.
  $('#np').classList.toggle('compact', state.npTab !== 'lyrics');

  const side = $('#np-side');
  side.innerHTML = `
    <div class="np-cover">${coverHtml(track?.coverArt || track?.albumId, { size: 900, alt: track?.title || '' })}</div>
    <div class="np-meta">
      <div class="eyebrow">${icon('wave')} Сейчас играет</div>
      <h2>${esc(track?.title || 'Ничего не играет')}</h2>
      <p class="np-artist">${esc(track?.artist || 'Выберите трек')}</p>
      <p class="muted">${esc(track?.album || '')}${track?.year ? ` · ${track.year}` : ''}</p>
      <div class="np-chips" id="np-chips">
        ${track ? `
          ${isYtmTrack(track) ? `<span class="chip ytm-chip" title="Источник: YouTube Music">YouTube</span>` : ''}
          <span class="chip">${(track.suffix || 'flac').toUpperCase()}</span>
          <span class="chip">${track.bitRate ? `${track.bitRate} kbps` : 'lossless'}</span>
          <span class="chip" id="np-buffer">буфер 0:00</span>
        ` : ''}
      </div>
      <div class="np-controls">
        <button class="icon-btn ${player.shuffle ? 'active' : ''}" data-action="shuffle" title="Перемешать">${icon('shuffle')}</button>
        <button class="icon-btn" data-action="prev" title="Предыдущий">${icon('prev')}</button>
        <button class="play-btn" data-action="toggle" title="${player.paused ? 'Играть' : 'Пауза'}">${icon(player.paused ? 'play' : 'pause')}</button>
        <button class="icon-btn" data-action="next" title="Следующий">${icon('next')}</button>
        <button class="icon-btn ${player.repeat !== 'off' ? 'active' : ''}" data-action="repeat" title="Повтор">${icon(player.repeat === 'one' ? 'repeatOne' : 'repeat')}</button>
      </div>
      <div class="np-actions">
        <button class="icon-btn like ${track && state.favorites.has(track.id) ? 'active' : ''}" data-action="like-current" title="В избранное">${icon(track && state.favorites.has(track.id) ? 'heart' : 'heartOutline')}</button>
        <button class="icon-btn dislike ${track && state.dislikes.has(track.id) ? 'active' : ''}" data-action="dislike-current" title="Не нравится">${icon(track && state.dislikes.has(track.id) ? 'thumbDown' : 'thumbDownOutline')}</button>
        <button class="icon-btn" data-action="add-to-playlist" data-id="${track?.id || ''}" ${track ? '' : 'disabled'} title="В плейлист">${icon('add')}</button>
        <button class="icon-btn" data-action="jump-album" ${track?.albumId ? '' : 'disabled'} title="К альбому">${icon('album')}</button>
      </div>
    </div>`;

  const panel = $('#np-panel');
  if (state.npTab === 'lyrics') renderLyricsPanel(panel, track);
  else if (state.npTab === 'eq') renderEqPanel(panel);
  else renderQueuePanel(panel);
}

// После докачки волны очередь в открытой панели должна показать новые треки.
function refreshQueuePanel() {
  if (state.npOpen && state.npTab === 'queue') renderNowPlaying();
}

async function renderLyricsPanel(panel, track) {
  if (!track) {
    panel.innerHTML = emptyPanel('lyrics', 'Текст появится здесь', 'Включите трек — и мы поищем файл .lrc рядом с аудио.');
    return;
  }

  panel.innerHTML = `<div class="panel-loading"><span class="spinner"></span>Ищу текст…</div>`;

  if (state.lyricsTrackId !== track.id || state.lyricsRefresh) {
    try {
      state.lyrics = await api.getLyrics(track.id, state.lyricsRefresh);
      state.lyricsTrackId = track.id;
      state.lyricsRefresh = false;
      state.lyricsActiveKey = null;
    } catch {
      state.lyrics = null;
    }
  }

  if (state.npTab !== 'lyrics') return;

  const lyrics = state.lyrics;
  if (!lyrics || (!lyrics.plain && !lyrics.synced?.length)) {
    panel.innerHTML = `<div class="panel-empty">
      <span class="empty-icon">${icon('lyrics')}</span>
      <h3>Текст не найден</h3>
      <p>Локального .lrc/.txt нет, интернет-поиск ничего не вернул. Можно попробовать ещё раз.</p>
      <button class="btn glass" data-action="refresh-lyrics">${icon('refresh')} Искать в интернете</button>
    </div>`;
    return;
  }

  const source =
    lyrics.source === 'lrclib'
      ? 'LRCLIB'
      : lyrics.source === 'local'
        ? 'локальный файл'
        : lyrics.source === 'lyrics.ovh'
          ? 'lyrics.ovh'
          : 'кэш';

  panel.innerHTML = `
    <div class="panel-title">
      <h3>Текст песни</h3>
      <span class="lyrics-source">${icon('wave')} ${esc(source)}</span>
      <button class="icon-btn" data-action="refresh-lyrics" title="Найти заново">${icon('refresh')}</button>
    </div>
    <div class="lyrics" id="lyrics-body">
      ${
        lyrics.synced?.length
          ? lyrics.synced
              .map(
                (line, index) =>
                  `<div class="lyric-line" data-index="${index}" data-time="${line.time_ms}">${esc(line.text)}</div>`,
              )
              .join('')
          : `<div class="lyrics-plain">${esc(lyrics.plain).replace(/\n/g, '<br />')}</div>`
      }
    </div>`;
  highlightLyrics();
}

function highlightLyrics() {
  if (state.npTab !== 'lyrics') return;
  const lines = $$('.lyric-line');
  if (!lines.length) return;
  const ms = player.currentTime * 1000;
  let active = -1;
  lines.forEach((line, index) => {
    if (Number(line.dataset.time) <= ms) active = index;
  });
  // Before the first timestamp, highlight the first line so the panel does
  // not look washed out while the intro plays.
  if (active < 0) active = 0;
  lines.forEach((line, index) => line.classList.toggle('active', index === active));
  const key = `${state.lyricsTrackId || ''}:${active}`;
  if (active >= 0 && state.lyricsActiveKey !== key) {
    state.lyricsActiveKey = key;
    lines[active].scrollIntoView({ block: 'center', behavior: 'smooth' });
  }
}

function emptyPanel(iconName, title, text) {
  return `<div class="panel-empty"><span class="empty-icon">${icon(iconName)}</span><h3>${esc(title)}</h3><p>${esc(text)}</p></div>`;
}

function renderEqPanel(panel) {
  const eq = player.eqState;
  panel.innerHTML = `
    <div class="panel-title">
      <h3>Эквалайзер</h3>
      <label class="switch">
        <input type="checkbox" id="eq-enabled" ${eq.enabled ? 'checked' : ''} />
        <span></span>
      </label>
    </div>
    <div class="eq-presets">
      ${Object.entries(EQ_PRESETS)
        .map(
          ([key, preset]) =>
            `<button class="chip-btn ${eq.preset === key ? 'active' : ''}" data-eq-preset="${key}">${esc(preset.name)}</button>`,
        )
        .join('')}
      <button class="chip-btn ${eq.preset === 'custom' ? 'active' : ''}" disabled>Своя</button>
    </div>
    <div class="eq ${eq.enabled ? '' : 'disabled'}">
      ${EQ_BANDS.map((frequency, index) => {
        const gain = Number(eq.gains[index]) || 0;
        const pct = ((12 - gain) / 24) * 100;
        return `
        <div class="eq-band">
          <span class="eq-value" id="eq-val-${index}">${gain > 0 ? '+' : ''}${gain}</span>
          <div class="eq-track" data-eq-band="${index}" role="slider" tabindex="0"
               aria-label="${frequency >= 1000 ? `${frequency / 1000} кГц` : `${frequency} Гц`}"
               aria-valuemin="-12" aria-valuemax="12" aria-valuenow="${gain}">
            <span class="eq-center"></span>
            <span class="eq-fill" style="top:${Math.min(pct, 50)}%;height:${Math.abs(50 - pct)}%"></span>
            <span class="eq-thumb" style="top:${pct}%"></span>
          </div>
          <span class="eq-freq">${frequency >= 1000 ? `${frequency / 1000}k` : frequency}</span>
        </div>`;
      }).join('')}
    </div>
    <div class="eq-foot">
      <span class="muted">10 полос · ±12 дБ</span>
      <button class="btn ghost" data-action="reset-eq">${icon('refresh')} Сбросить</button>
    </div>`;
}

function renderQueuePanel(panel) {
  const queue = player.queue;
  const remaining = remainingAfterCurrent(queue.length, player.index);
  const title = state.liveMode
    ? `<h3>Поток · осталось ${remaining}</h3>`
    : `<h3>Очередь</h3><span class="muted">${queue.length} ${plural(queue.length, 'трек', 'трека', 'треков')}</span>`;
  panel.innerHTML = `
    <div class="panel-title">${title}</div>
    ${
      queue.length
        ? `<div class="queue-list" id="queue-list">${queue
            .map(
              (track, index) => `
              <button class="queue-row ${index === player.index ? 'active' : ''}" data-action="play-queue" data-index="${index}" data-track-id="${track.id}">
                <span class="queue-drag-handle">${icon('menu')}</span>
                <span class="queue-cover">${coverHtml(track.coverArt || track.albumId, { size: 80 })}</span>
                <span class="queue-main"><strong>${esc(track.title)}</strong><small>${esc(track.artist || '')}</small></span>
                ${sourceBadge(track)}
                <span class="queue-time">${formatTime(track.duration)}</span>
              </button>`,
            )
            .join('')}</div>`
        : emptyPanel('queue', 'Очередь пуста', 'Нажмите на трек или альбом, чтобы начать воспроизведение.')
    }`;
  
  // Инициализация Sortable для drag-and-drop
  const queueList = $('#queue-list');
  if (queueList && queue.length > 0) {
    new Sortable(queueList, {
      animation: 150,
      handle: '.queue-drag-handle',
      ghostClass: 'queue-row-ghost',
      dragClass: 'queue-row-drag',
      onEnd: (evt) => {
        if (evt.oldIndex !== evt.newIndex) {
          player.moveInQueue(evt.oldIndex, evt.newIndex);
          // Перерендерить очередь после перемещения
          setTimeout(() => renderQueuePanel(panel), 50);
        }
      },
    });
  }
}

// ---------------------------------------------------------------------------
// Player UI sync
// ---------------------------------------------------------------------------

function updateTrackUi() {
  const track = player.track;
  const title = $('#pb-title');
  const artist = $('#pb-artist');
  const cover = $('#pb-cover-img');
  const qualityFormat = $('#quality-format');
  const qualityDetail = $('#quality-detail');

  if (!track) {
    title.textContent = 'Ничего не играет';
    artist.textContent = 'Выберите трек';
    $('.pb-cover').classList.remove('loaded');
    qualityFormat.textContent = '—';
    qualityDetail.textContent = '';
    updateMediaSession(null);
    return;
  }

  title.textContent = track.title || '';
  artist.textContent = [track.artist, track.album].filter(Boolean).join(' · ');
  artist.title = '';
  artist.classList.remove('pb-error');
  if (track.coverArt || track.albumId) {
    cover.src = api.coverUrl(track.coverArt || track.albumId, 160);
    cover.onload = () => $('.pb-cover').classList.add('loaded');
  } else {
    cover.removeAttribute('src');
    $('.pb-cover').classList.remove('loaded');
  }
  qualityFormat.textContent = (track.suffix || 'flac').toUpperCase();
  const sourceChip = $('#pb-source');
  if (sourceChip) {
    sourceChip.hidden = !isYtmTrack(track);
  }
  qualityDetail.textContent = [
    track.bitRate ? `${track.bitRate} kbps` : null,
    track.size ? formatBytes(track.size) : null,
  ]
    .filter(Boolean)
    .join(' · ');
  updatePlayerRating();
  updateMediaSession(track);
}

function updateMediaSession(track) {
  if (!('mediaSession' in navigator)) return;
  
  if (!track) {
    navigator.mediaSession.metadata = null;
    return;
  }
  
  navigator.mediaSession.metadata = new MediaMetadata({
    title: track.title || 'Без названия',
    artist: track.artist || 'Неизвестный артист',
    album: track.album || '',
    artwork: [
      { src: api.coverUrl(track.coverArt || track.albumId, 96), sizes: '96x96', type: 'image/jpeg' },
      { src: api.coverUrl(track.coverArt || track.albumId, 128), sizes: '128x128', type: 'image/jpeg' },
      { src: api.coverUrl(track.coverArt || track.albumId, 256), sizes: '256x256', type: 'image/jpeg' },
      { src: api.coverUrl(track.coverArt || track.albumId, 512), sizes: '512x512', type: 'image/jpeg' },
    ],
  });
}

// MediaSession handlers (один раз при загрузке)
if ('mediaSession' in navigator) {
  navigator.mediaSession.setActionHandler('play', () => player.play());
  navigator.mediaSession.setActionHandler('pause', () => player.pause());
  navigator.mediaSession.setActionHandler('previoustrack', () => player.prev());
  navigator.mediaSession.setActionHandler('nexttrack', () => player.next());
  navigator.mediaSession.setActionHandler('seekto', (details) => {
    if (details.seekTime !== undefined) {
      player.seekTo(details.seekTime);
    }
  });
  navigator.mediaSession.setActionHandler('seekbackward', (details) => {
    player.seekBy(-(details.seekOffset || 10));
  });
  navigator.mediaSession.setActionHandler('seekforward', (details) => {
    player.seekBy(details.seekOffset || 10);
  });
}

function updateTimeUi() {
  const duration = player.duration;
  const current = player.currentTime;
  const percent = duration ? (current / duration) * 100 : 0;

  $('#cur-time').textContent = formatTime(current);
  $('#total-time').textContent = formatTime(duration);
  $('#seek').value = String(percent);
  $('#seek-fill').style.width = `${percent}%`;
  // The now-playing sheet has its own, larger seek control for touch screens.
  const npSeek = $('#np-seek');
  if (npSeek) {
    npSeek.value = String(percent);
    $('#np-seek-fill').style.width = `${percent}%`;
    $('#np-cur-time').textContent = formatTime(current);
    $('#np-total-time').textContent = formatTime(duration);
  }
  updateBufferUi();
  highlightLyrics();
}

function updateBufferUi() {
  const buffer = player.buffered;
  $('#seek-buffer').style.width = `${buffer.percent}%`;
  const npBufferFill = $('#np-seek-buffer');
  if (npBufferFill) npBufferFill.style.width = `${buffer.percent}%`;

  const npBuffer = $('#np-buffer');
  if (npBuffer) {
    npBuffer.textContent = `буфер ${formatTime(buffer.ahead)}`;
    npBuffer.title = `Загружено ${formatBytes(player.estimatedBufferedBytes())}`;
  }

  const detail = $('#quality-detail');
  if (detail && player.track) {
    detail.textContent = [
      player.track.bitRate ? `${player.track.bitRate} kbps` : null,
      player.track.size ? formatBytes(player.track.size) : null,
      `буфер ${formatTime(buffer.ahead)}`,
    ]
      .filter(Boolean)
      .join(' · ');
  }
}

function updatePlayState() {
  const playing = !player.paused && !!player.track;
  $('#play-btn').innerHTML = icon(playing ? 'pause' : 'play');
  $('#pb-cover').classList.toggle('playing', playing);
  const npPlay = $('.np-controls [data-action="toggle"]');
  if (npPlay) {
    npPlay.innerHTML = icon(playing ? 'pause' : 'play');
    npPlay.title = playing ? 'Пауза' : 'Играть';
  }
  // Highlight current track rows across every list (server + YouTube).
  const currentId = player.track?.id || null;
  $$('.track-row').forEach((row) => {
    row.classList.toggle('playing', !!currentId && row.dataset.trackId === currentId);
  });
}

function updateModeUi() {
  $('#shuffle-btn').classList.toggle('active', player.shuffle);
  $('#repeat-btn').classList.toggle('active', player.repeat !== 'off');
  $('#repeat-btn').innerHTML = icon(player.repeat === 'one' ? 'repeatOne' : 'repeat');
  const npShuffle = $('.np-controls [data-action="shuffle"]');
  if (npShuffle) npShuffle.classList.toggle('active', player.shuffle);
  const npRepeat = $('.np-controls [data-action="repeat"]');
  if (npRepeat) {
    npRepeat.classList.toggle('active', player.repeat !== 'off');
    npRepeat.innerHTML = icon(player.repeat === 'one' ? 'repeatOne' : 'repeat');
  }
}

function updateVolumeUi() {
  $('#volume').value = String(player.volumePercent);
  const name =
    player.volumePercent === 0 ? 'volumeOff' : player.volumePercent < 50 ? 'volumeDown' : 'volumeUp';
  $('#volume-btn').innerHTML = icon(name);
  const npVolume = $('#np-volume');
  if (npVolume) {
    npVolume.value = String(player.volumePercent);
    const npIcon = $('#np-volume-icon');
    if (npIcon) npIcon.innerHTML = icon(name);
  }
}

// ---------------------------------------------------------------------------
// Event wiring
// ---------------------------------------------------------------------------

// ---------------------------------------------------------------------------
// Auth / account
// ---------------------------------------------------------------------------

/** Аватар: если к профилю привязан YouTube — берём его фотографию. */
function avatarPhoto() {
  const photo = state.ytmStatus?.account?.photo;
  return typeof photo === 'string' && photo.startsWith('http') ? photo : '';
}

function avatarHtml(name, className = 'user-avatar') {
  const photo = avatarPhoto();
  if (photo) {
    return `<span class="${className} has-photo"><img src="${esc(photo)}" alt="" referrerpolicy="no-referrer" /></span>`;
  }
  return `<span class="${className}">${esc(initials(name))}</span>`;
}

function updateUserUi() {
  const name = displayName();
  const avatar = $('#user-avatar');
  const label = $('#user-name');
  const photo = avatarPhoto();
  if (avatar) {
    if (photo) {
      avatar.classList.add('has-photo');
      avatar.innerHTML = `<img src="${esc(photo)}" alt="" referrerpolicy="no-referrer" />`;
    } else {
      avatar.classList.remove('has-photo');
      avatar.textContent = initials(name);
    }
  }
  if (label) label.textContent = name;
}

function authView(mode) {
  const screen = $('#auth-screen');
  if (!screen) return;
  screen.hidden = false;
  document.body.classList.add('auth-locked');
  $('#auth-login-view').hidden = mode !== 'login';
  $('#auth-register-view').hidden = mode !== 'register';
  setTimeout(() => $(mode === 'login' ? '#login-username' : '#register-invite')?.focus(), 60);
}

function showLogin() {
  authView('login');
}

/** Invite sign-up. The code is checked first, so the visitor sees who
 *  invited them before choosing a password. */
async function showRegister(invite = '') {
  authView('register');
  const input = $('#register-invite');
  const hint = $('#register-invite-hint');
  input.value = invite.trim();
  if (!invite.trim()) {
    hint.textContent = 'Вставьте код приглашения от администратора.';
    return;
  }
  hint.textContent = 'Проверяю приглашение…';
  try {
    const info = await api.checkInvite(invite.trim());
    hint.innerHTML = `Приглашение от <strong>${esc(info.invitedBy)}</strong>${info.isAdmin ? ' · администратор' : ''}`;
  } catch (error) {
    hint.textContent = error.message || 'Приглашение недействительно';
  }
}

function hideLogin() {
  const screen = $('#auth-screen');
  if (!screen) return;
  screen.hidden = true;
  document.body.classList.remove('auth-locked');
}

async function bootstrap() {
  try {
    state.authConfig = await api.getAuthConfig();
    const session = await api.getSession();
    if (!session.user) {
      showLogin();
      if (location.hash.startsWith('#/register')) route();
      return;
    }
    state.me = session.user;
    state.meSettings = session.settings;
    applyTheme(session.settings?.theme || localStorage.getItem('rustream.theme') || 'violet');
    // Аватар берём из YouTube, если профиль привязан — грузим статус один раз.
    state.ytmStatus = await api.getYtmStatus().catch(() => null);
    updateUserUi();
    hideLogin();
    await Promise.all([loadFavorites(), loadMeStats()]);
    restorePlayback();
    await syncPlayerFromServer();
    route();
  } catch (error) {
    if (!isAuthError(error)) console.error(error);
    showLogin();
  }
}

function setLiveMode(value) {
  state.liveMode = !!value;
  if (!value) state.liveSessionId = null;
  player.setLiveMode(!!value);
}

// --- Синхронизация очереди между устройствами --------------------------------
// Раньше очередь жила только в localStorage: на телефоне и ноутбуке были
// разные треки. Теперь снимок состояния лежит на сервере у профиля.

const PLAYER_SYNC_KEY = 'rustream.playerSyncedAt';
let playerPushTimer = null;

/** Серверный updatedAt, который это устройство уже видело/записало.
 *  Сравниваем только серверные метки — часы телефона и сервера расходятся,
 *  из-за чего состояние раньше могло не применяться вообще. */
function playerSyncedAt() {
  return Number(localStorage.getItem(PLAYER_SYNC_KEY)) || 0;
}

function setPlayerSyncedAt(at) {
  if (Number(at) > 0) localStorage.setItem(PLAYER_SYNC_KEY, String(at));
}

function pushPlayerState() {
  if (!state.me || !player.queue.length) return;
  if (state.skipPushUntil && Date.now() < state.skipPushUntil) return;
  clearTimeout(playerPushTimer);
  playerPushTimer = setTimeout(async () => {
    try {
      const saved = await api.savePlayerState(player.snapshotState());
      setPlayerSyncedAt(saved?.updatedAt);
    } catch {
      /* сеть пропала — попробуем на следующем событии */
    }
  }, 3000);
}

async function syncPlayerFromServer({ force = false } = {}) {
  let remote;
  try {
    remote = await api.getPlayerState();
  } catch {
    return;
  }
  const remoteAt = Number(remote?.updatedAt) || 0;
  const snapshot = remote?.state;
  if (!snapshot?.queue?.length) return;

  // Уже видели эту версию — не дёргаем плеер зря.
  if (!force && remoteAt <= playerSyncedAt()) return;

  // Не перебиваем то, что человек слушает прямо сейчас на этом устройстве,
  // если только это не тот же трек (тогда просто обновляем очередь).
  const remoteTrack = snapshot.queue[Math.min(Number(snapshot.index) || 0, snapshot.queue.length - 1)];
  const sameTrack = remoteTrack?.id && remoteTrack.id === player.track?.id;
  if (!force && !player.paused && !sameTrack) return;

  const applied = player.applyRemote(snapshot);
  if (!applied) return;

  setPlayerSyncedAt(remoteAt);
  // Не отправляем только что полученное состояние обратно — иначе два
  // открытых устройства будут гонять его по кругу.
  state.skipPushUntil = Date.now() + 5000;
  state.liveMode = !!applied.liveMode;
  updateTrackUi();
  updatePlayState();
  updateTimeUi();
  if (location.hash.startsWith('#/live')) route();
}

// Подхватываем изменения, даже если вкладка уже открыта.
setInterval(() => {
  if (!document.hidden) syncPlayerFromServer();
}, 30000);

document.addEventListener('visibilitychange', () => {
  if (!document.hidden) syncPlayerFromServer();
});

// Отправляем состояние, когда трек/очередь реально меняются, и при уходе.
player.addEventListener('track', pushPlayerState);
player.addEventListener('queue', pushPlayerState);
player.addEventListener('state', pushPlayerState);
window.addEventListener('pagehide', () => {
  if (!state.me || !player.queue.length) return;
  try {
    fetch('/api/me/player', {
      method: 'PUT',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify({ state: player.snapshotState() }),
      keepalive: true,
    }).catch(() => {});
  } catch {
    /* страница закрывается — молча */
  }
});

function restorePlayback() {
  const saved = player.restore();
  if (!saved) return;
  state.liveMode = !!saved.liveMode;
  updateTrackUi();
  updatePlayState();
  updateModeUi();
  updateTimeUi();
}

// --- Live: докачка волны заранее ------------------------------------------
// Пока очередь играет, держим в ней запас: запрос идёт во время трека, поэтому
// стык не превращается в паузу, а queueend остаётся запасным вариантом.
const liveRefill = new LiveRefill({
  fetchNext: (count) => api.getLiveSessionNext(state.liveSessionId, count),
  getQueue: () => player.queue,
  append: (fresh) => {
    player.appendTracks(fresh);
    pushPlayerState();
    refreshQueuePanel();
  },
});

function preloadLiveQueue() {
  if (!state.liveMode || !state.liveSessionId) return;
  liveRefill.onTrackChange(player.index).catch(() => {
    // Ошибку уже учёл backoff — повторим на следующем треке, не мешая воспроизведению.
  });
}

player.addEventListener('track', preloadLiveQueue);

async function startLive() {
  try {
    toast('Собираю персональный поток…');
    const anchor = player.queue[player.index];
    const session = await api.createLiveSession(
      undefined,
      LIVE_REFILL.batch,
      anchor ? { type: 'track', id: anchor.id } : null,
    );
    if (!session.tracks.length) return toast('В библиотеке пока нет треков', 'warn');
    setLiveMode(true);
    state.liveSessionId = session.sessionId;
    liveRefill.reset();
    state.currentTracks = session.tracks;
    await player.playTracks(session.tracks, 0);
    toast('Live включён');
    if (location.hash.startsWith('#/live')) route();
  } catch (error) {
    if (handleAuthError(error)) return;
    toast(error.message, 'error');
  }
}

async function playMix(index) {
  const mix = state.liveMixes[index];
  if (!mix?.tracks?.length) return toast('В этом миксе пока нет треков', 'warn');
  setLiveMode(false);
  state.currentTracks = mix.tracks;
  await player.playTracks(mix.tracks, 0);
  toast(`Играет: ${mix.title}`);
}

const THEMES = [
  { id: 'violet', name: 'Фиолетовая' },
  { id: 'ocean', name: 'Океан' },
  { id: 'sunset', name: 'Закат' },
  { id: 'forest', name: 'Лес' },
  { id: 'mono', name: 'Моно' },
];

const HEX_THEME = /^#[0-9a-f]{6}$/i;

// --- Цветовая математика для «своего цвета» --------------------------------
// Пользователь выбирает один цвет. Из него выводим весь тон: подкрашиваем
// поверхности, строим контейнеры и подбираем on-цвета по яркости, чтобы
// текст на кнопках никогда не сливался.

function hexToRgb(hex) {
  const value = hex.replace('#', '');
  return {
    r: parseInt(value.slice(0, 2), 16),
    g: parseInt(value.slice(2, 4), 16),
    b: parseInt(value.slice(4, 6), 16),
  };
}

function rgbToHex({ r, g, b }) {
  const clamp = (v) => Math.max(0, Math.min(255, Math.round(v)));
  return `#${[clamp(r), clamp(g), clamp(b)].map((v) => v.toString(16).padStart(2, '0')).join('')}`;
}

function mix(a, b, weight) {
  const x = hexToRgb(a);
  const y = hexToRgb(b);
  return rgbToHex({
    r: x.r * weight + y.r * (1 - weight),
    g: x.g * weight + y.g * (1 - weight),
    b: x.b * weight + y.b * (1 - weight),
  });
}

/** Относительная яркость по WCAG. */
function luminance(hex) {
  const { r, g, b } = hexToRgb(hex);
  const channel = (v) => {
    const s = v / 255;
    return s <= 0.03928 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
  };
  return 0.2126 * channel(r) + 0.7152 * channel(g) + 0.0722 * channel(b);
}

/** Читаемый текст поверх указанного фона. */
function readableOn(background) {
  return luminance(background) > 0.42 ? '#1a1917' : '#ffffff';
}

/** Перекрасить интерфейс под произвольный акцент. */
function applyCustomPalette(hex) {
  const light = document.documentElement.classList.contains('light-mode');
  const baseSurface = light ? '#faf8f4' : '#101013';
  const baseContainer = light ? '#efece4' : '#17171c';

  // Поверхности слегка уходят в оттенок акцента — фон перестаёт быть «никаким».
  const tintAmount = light ? 0.06 : 0.1;
  const surface = mix(hex, baseSurface, tintAmount);
  const container = mix(hex, baseContainer, tintAmount * 1.25);
  const containerHigh = mix(hex, light ? '#e9e5dc' : '#1d1d23', tintAmount * 1.4);

  const primaryContainer = mix(hex, light ? '#ffffff' : '#101013', light ? 0.22 : 0.3);

  const style = document.body.style;
  style.setProperty('--primary', hex);
  style.setProperty('--on-primary', readableOn(hex));
  style.setProperty('--primary-container', primaryContainer);
  style.setProperty('--on-primary-container', readableOn(primaryContainer));
  style.setProperty('--surface', surface);
  style.setProperty('--surface-container', container);
  style.setProperty('--surface-container-high', containerHigh);
  style.setProperty('--surface-container-highest', mix(hex, containerHigh, 0.5));
  style.setProperty('--surface-container-low', mix(hex, surface, 0.5));
}

/** Снять inline-палитру, когда выбран готовый пресет. */
function clearCustomPalette() {
  const style = document.body.style;
  [
    '--primary',
    '--on-primary',
    '--primary-container',
    '--on-primary-container',
    '--surface',
    '--surface-container',
    '--surface-container-high',
    '--surface-container-highest',
    '--surface-container-low',
  ].forEach((name) => style.removeProperty(name));
}

function applyTheme(theme) {
  const preset = THEMES.some((item) => item.id === theme);
  const value = preset ? theme : HEX_THEME.test(theme || '') ? theme.toLowerCase() : 'violet';
  state.theme = value;
  document.body.dataset.theme = preset ? value : 'custom';
  localStorage.setItem('rustream.theme', value);
  if (preset) {
    clearCustomPalette();
  } else {
    applyCustomPalette(value);
  }
}

function applyColorMode(mode) {
  const effectiveMode = mode === 'auto' 
    ? (window.matchMedia('(prefers-color-scheme: light)').matches ? 'light' : 'dark')
    : mode;
  
  document.documentElement.classList.toggle('light-mode', effectiveMode === 'light');

  // «Свой цвет» строит поверхности от текущего режима — пересчитываем.
  if (state.theme && HEX_THEME.test(state.theme)) applyCustomPalette(state.theme);
}

// Инициализация color mode при загрузке
(function initColorMode() {
  const savedMode = localStorage.getItem('colorMode') || 'dark';
  applyColorMode(savedMode);
  
  // Слушать изменения системной темы для режима 'auto'
  window.matchMedia('(prefers-color-scheme: light)').addEventListener('change', () => {
    const mode = localStorage.getItem('colorMode');
    if (mode === 'auto') {
      applyColorMode('auto');
    }
  });
})();

// --- Плотность интерфейса --------------------------------------------------
const DENSITIES = [
  { id: 'compact', name: 'Компактно' },
  { id: 'default', name: 'Обычно' },
  { id: 'large', name: 'Крупно' },
];

function applyDensity(value) {
  const next = DENSITIES.some((item) => item.id === value) ? value : 'default';
  state.density = next;
  document.documentElement.dataset.density = next;
  localStorage.setItem('rustream.density', next);
}

(function initDensity() {
  applyDensity(localStorage.getItem('rustream.density') || 'default');
})();

/** Persist the choice in the profile so every device follows it. */
async function saveTheme(theme) {
  applyTheme(theme);
  try {
    await api.updateMe({ theme: state.theme });
    state.meSettings = { ...(state.meSettings || {}), theme: state.theme };
  } catch (error) {
    toast(error.message, 'error');
  }
}

function settingsBody(users) {
  const settings = state.meSettings || {};
  const lastfmReady = state.authConfig?.lastfm;
  const lastfmConfig = state.lastfmConfig || {};
  return `
    <div class="settings-sections">
      <section class="settings-section">
        <h4>${icon('person')} Профиль</h4>
        <form id="settings-profile-form" class="settings-form">
          <label class="field"><span>Отображаемое имя</span>
            <input class="input" id="settings-display-name" value="${esc(state.me?.displayName || '')}" />
          </label>
          <button class="btn tonal" type="submit">Сохранить имя</button>
        </form>
        <div class="settings-meta">
          <span>Логин: <strong>${esc(state.me?.username || '')}</strong></span>
          ${state.me?.isAdmin ? '<span class="chip">администратор</span>' : ''}
        </div>
      </section>

      <section class="settings-section">
        <h4>${icon('palette')} Оформление</h4>
        <p class="muted small">Цветовая тема сохраняется в аккаунте и применяется на всех устройствах.</p>
        <div class="theme-picker">
          ${THEMES.map(
            (theme) => `<button class="theme-swatch ${state.theme === theme.id ? 'active' : ''}" data-theme-choice="${theme.id}" title="${theme.name}">
              <span class="swatch-dot theme-${theme.id}"></span><span>${theme.name}</span>
            </button>`,
          ).join('')}
        </div>
      </section>

      <section class="settings-section">
        <h4>${icon('radio')} Скробблинг</h4>
        <p class="muted small">История и статистика пишутся локально всегда. Внешние сервисы получают прослушивания только после подключения.</p>
        <div class="settings-sub">
          <h5>Что отправлять</h5>
          <label class="switch">
            <input type="checkbox" id="settings-scrobble-enabled" ${settings.scrobbleEnabled === false ? '' : 'checked'} />
            <span>Отправлять прослушивания в Last.fm и ListenBrainz</span>
          </label>
          <label class="switch">
            <input type="checkbox" id="settings-scrobble-ytm" ${settings.scrobbleYtm === false ? '' : 'checked'} ${settings.scrobbleEnabled === false ? 'disabled' : ''} />
            <span>Включая треки, которые играют с YouTube</span>
          </label>
          <p class="muted small">Локальная история и статистика ведутся всегда; эти галочки влияют только на внешние сервисы.</p>
          <button class="btn tonal" data-settings-action="save-scrobble-prefs">${icon('check')} Сохранить настройки скробблинга</button>
        </div>
        <div class="settings-sub">
          <h5>ListenBrainz — проще всего</h5>
          <p class="muted small">Бесплатно, без модерации и ключей приложения: нужен только личный токен. Скробблы клиенты шлют серверу (стандартный /rest/scrobble), а сервер доставляет их в ListenBrainz с ретраями — в самом клиенте прямую отправку в LB надо выключить, иначе будут дубли.</p>
          <ol class="steps">
            <li>Откройте <a class="inline-link" href="https://listenbrainz.org/settings/" target="_blank" rel="noreferrer">listenbrainz.org/settings</a> и войдите.</li>
            <li>Скопируйте «User token».</li>
            <li>Вставьте его в поле ниже и сохраните.</li>
          </ol>
          <label class="field"><span>ListenBrainz token</span>
            <input class="input" id="settings-listenbrainz" name="listenbrainz-token" autocomplete="off" spellcheck="false" data-lpignore="true" placeholder="токен из listenbrainz.org/settings" />
          </label>
          <div class="settings-status">
            <span class="status-dot ${settings.listenbrainzConnected ? 'on' : ''}"></span>
            ListenBrainz: ${settings.listenbrainzConnected ? `подключён${settings.listenbrainzUsername ? ` как ${esc(settings.listenbrainzUsername)}` : ''}` : 'не подключён'}
          </div>
          <p class="muted small">После подключения в «Плейлистах» появятся подборки ListenBrainz (Daily Jams, Weekly Jams, Weekly Exploration, «Непрослушанный микс»), которые сервер обновляет сам.</p>
          <div class="settings-inline">
            <button class="btn primary" data-settings-action="save-scrobbling" data-scope="listenbrainz">${icon('check')} Сохранить токен</button>
            <button class="btn ghost" data-settings-action="lb-disconnect" ${settings.listenbrainzConnected ? '' : 'disabled'}>Отключить</button>
          </div>
        </div>

        <div class="settings-sub">
          <h5>Last.fm</h5>
          <p class="muted small">Тоже бесплатно, но серверу нужны ключи приложения — их создаёт администратор один раз.</p>
        <div class="settings-status">
          <span class="status-dot ${settings.lastfmConnected ? 'on' : ''}"></span>
          Last.fm: ${settings.lastfmConnected ? `подключён${settings.lastfmUsername ? ` как ${esc(settings.lastfmUsername)}` : ''}` : 'не подключён'}
        </div>
        <div class="settings-inline">
          <button class="btn glass" data-settings-action="lastfm-connect" ${lastfmReady ? '' : 'disabled'}>${icon('wave')} Подключить Last.fm</button>
          <button class="btn ghost" data-settings-action="lastfm-complete" ${settings.lastfmConnected ? 'disabled' : ''}>Завершить</button>
        </div>
        ${lastfmReady ? '' : '<p class="muted small">Для авторизации Last.fm нужны ключи приложения ниже (или в config.toml).</p>'}
        ${state.me?.isAdmin ? `
          <div class="settings-sub">
            <h5>Ключи приложения Last.fm</h5>
            <p class="muted small">Создайте приложение на last.fm/api/account/create. Ключи пишутся в config.toml и применяются сразу.</p>
            <label class="field"><span>API key</span>
              <input class="input" id="settings-lastfm-api-key" name="lastfm-api-key" autocomplete="off" autocapitalize="none" spellcheck="false" data-lpignore="true" value="${esc(lastfmConfig.apiKey || '')}" placeholder="32 символа" />
            </label>
            <label class="field"><span>API secret</span>
              <input class="input" id="settings-lastfm-api-secret" name="lastfm-api-secret" type="password" autocomplete="new-password" data-lpignore="true" placeholder="${lastfmConfig.apiSecretSet ? 'секрет уже сохранён — оставьте пустым' : 'секрет приложения'}" />
            </label>
            <div class="settings-inline">
              <button class="btn tonal" data-settings-action="save-lastfm-app">Сохранить ключи приложения</button>
              <button class="btn ghost danger" data-settings-action="clear-lastfm-app">Удалить ключи</button>
            </div>
          </div>` : ''}
        <label class="field"><span>Last.fm session key (вручную)</span>
          <input class="input" id="settings-lastfm-key" name="lastfm-session-key" autocomplete="off" spellcheck="false" data-lpignore="true" placeholder="оставьте пустым, чтобы не менять" />
        </label>
        <button class="btn tonal" data-settings-action="save-scrobbling" data-scope="lastfm">Сохранить Last.fm</button>
        </div>
      </section>

      <section class="settings-section">
        <h4>${icon('settings')} Безопасность</h4>
        <form id="settings-password-form" class="settings-form">
          <label class="field"><span>Текущий пароль</span>
            <span class="input-wrap">
              <input class="input" id="settings-current-password" type="password" autocomplete="current-password" />
              <button class="reveal-btn" type="button" data-action="toggle-password" data-target="settings-current-password" aria-label="Показать пароль">${icon('eye')}</button>
            </span>
          </label>
          <label class="field"><span>Новый пароль</span>
            <span class="input-wrap">
              <input class="input" id="settings-new-password" type="password" autocomplete="new-password" />
              <button class="reveal-btn" type="button" data-action="toggle-password" data-target="settings-new-password" aria-label="Показать пароль">${icon('eye')}</button>
            </span>
          </label>
          <button class="btn tonal" type="submit">Сменить пароль</button>
        </form>
      </section>

      <section class="settings-section">
        <h4>${icon('library')} Библиотека</h4>
        <p class="muted small">Сканер перечитывает папки каждые ${state.authConfig?.scanInterval || 300} секунд. Новые файлы появятся автоматически.</p>
        <div class="settings-inline">
          <button class="btn glass" data-settings-action="rescan">${icon('refresh')} Пересканировать сейчас</button>
          <button class="btn ghost danger" data-settings-action="clear-history">${icon('delete')} Очистить историю</button>
        </div>
      </section>

      ${state.me?.isAdmin ? `
      <section class="settings-section">
        <h4>${icon('person')} Пользователи</h4>
        <p class="muted small">Новый человек может войти двумя способами: вы создаёте ему логин и пароль здесь, либо выдаёте код приглашения — блок «Приглашения» на странице профиля.</p>
        <div class="user-list" id="settings-user-list">
          ${(users || []).map((user) => `
            <div class="user-row">
              <span class="user-avatar small">${esc(initials(user.displayName || user.username))}</span>
              <span class="user-row-main"><strong>${esc(user.displayName || user.username)}</strong><small>@${esc(user.username)}${user.isAdmin ? ' · админ' : ''}</small></span>
              ${user.id === state.me?.id ? '<span class="chip">вы</span>' : `<button class="icon-btn" data-settings-action="delete-user" data-id="${user.id}" title="Удалить">${icon('delete')}</button>`}
            </div>`).join('')}
        </div>
        <div class="settings-form user-create">
          <label class="field"><span>Логин</span><input class="input" id="new-user-name" autocapitalize="none" /></label>
          <label class="field"><span>Пароль</span>
            <span class="input-wrap">
              <input class="input" id="new-user-password" type="password" autocomplete="new-password" />
              <button class="reveal-btn" type="button" data-action="toggle-password" data-target="new-user-password" aria-label="Показать пароль">${icon('eye')}</button>
            </span>
          </label>
          <label class="field"><span>Имя</span><input class="input" id="new-user-display" /></label>
          <label class="checkline"><input type="checkbox" id="new-user-admin" /> Администратор</label>
          <button class="btn tonal" data-settings-action="create-user">Добавить пользователя</button>
        </div>
      </section>` : ''}

      <section class="settings-section">
        <h4>${icon('logout')} Сеанс</h4>
        <p class="muted small">Вход действует 90 дней и продлевается автоматически, пока вы пользуетесь сайтом. Subsonic API: логин <code>${esc(state.me?.username || '')}</code>, пароль — ваш пароль. Ключ API: <code>${esc(settings.subsonicApiKey || '—')}</code></p>
        <button class="btn ghost danger" data-settings-action="logout">${icon('logout')} Выйти из аккаунта</button>
      </section>
    </div>`;
}

async function openSettings() {
  if (!state.me) return showLogin();
  let users = [];
  if (state.me.isAdmin) {
    try {
      [users, state.lastfmConfig] = await Promise.all([
        api.listUsers(),
        api.getLastfmConfig().catch(() => ({})),
      ]);
    } catch (error) {
      handleAuthError(error);
    }
  }

  showModal({
    title: 'Аккаунт и настройки',
    body: settingsBody(users),
    onMount: (modal) => {
      $('#settings-profile-form', modal)?.addEventListener('submit', async (event) => {
        event.preventDefault();
        try {
          await api.updateProfile($('#settings-display-name', modal).value.trim());
          state.me.displayName = $('#settings-display-name', modal).value.trim();
          updateUserUi();
          toast('Имя обновлено');
        } catch (error) {
          toast(error.message, 'error');
        }
      });

      $('#settings-scrobble-enabled', modal)?.addEventListener('change', (event) => {
        const ytmInput = $('#settings-scrobble-ytm', modal);
        if (ytmInput) ytmInput.disabled = !event.target.checked;
      });

      $('#settings-password-form', modal)?.addEventListener('submit', async (event) => {
        event.preventDefault();
        try {
          await api.changePassword(
            $('#settings-current-password', modal).value,
            $('#settings-new-password', modal).value,
          );
          $('#settings-current-password', modal).value = '';
          $('#settings-new-password', modal).value = '';
          toast('Пароль изменён');
        } catch (error) {
          toast(error.message, 'error');
        }
      });

      modal.addEventListener('click', async (event) => {
        const themeButton = event.target.closest('[data-theme-choice]');
        if (themeButton) {
          const theme = themeButton.dataset.themeChoice;
          applyTheme(theme);
          $$('.theme-swatch', modal).forEach((item) =>
            item.classList.toggle('active', item.dataset.themeChoice === theme),
          );
          try {
            await api.updateProfile(state.me.displayName || state.me.username, theme);
            state.meSettings = { ...(state.meSettings || {}), theme };
            toast('Тема сохранена');
          } catch (error) {
            toast(error.message, 'error');
          }
          return;
        }

        const button = event.target.closest('[data-settings-action]');
        if (!button) return;
        const action = button.dataset.settingsAction;

        if (action === 'save-scrobble-prefs') {
          const enabled = $('#settings-scrobble-enabled', modal).checked;
          const ytm = $('#settings-scrobble-ytm', modal).checked;
          try {
            await api.saveScrobbling({ scrobbleEnabled: enabled, scrobbleYtm: ytm });
            state.meSettings = { ...(state.meSettings || {}), scrobbleEnabled: enabled, scrobbleYtm: ytm };
            const ytmInput = $('#settings-scrobble-ytm', modal);
            if (ytmInput) ytmInput.disabled = !enabled;
            toast('Настройки скробблинга сохранены');
          } catch (error) {
            toast(error.message, 'error');
          }
          return;
        }

        if (action === 'logout') {
          await api.logout().catch(() => {});
          location.reload();
          return;
        }
        if (action === 'rescan') {
          button.classList.add('spin');
          await api.rescan().catch((error) => toast(error.message, 'error'));
          setTimeout(() => {
            button.classList.remove('spin');
            toast('Сканирование запущено');
          }, 1200);
          return;
        }
        if (action === 'clear-history') {
          if (!confirm('Удалить всю историю прослушиваний этого аккаунта?')) return;
          try {
            await api.clearHistory();
            cache.meStats = null;
            state.meStats = null;
            toast('История очищена');
            const me = await api.getMe();
            state.meSettings = me.settings;
          } catch (error) {
            toast(error.message, 'error');
          }
          return;
        }
        if (action === 'lastfm-connect') {
          try {
            const result = await api.lastfmConnect();
            window.open(result.url, '_blank', 'noopener');
            toast('Подтвердите доступ на Last.fm, затем нажмите «Завершить»');
          } catch (error) {
            toast(error.message, 'error');
          }
          return;
        }
        if (action === 'lastfm-complete') {
          try {
            const result = await api.lastfmComplete();
            toast(`Last.fm подключён${result.username ? `: ${result.username}` : ''}`);
            const me = await api.getMe();
            state.meSettings = me.settings;
            closeModal();
            openSettings();
          } catch (error) {
            toast(error.message, 'error');
          }
          return;
        }
        if (action === 'save-lastfm-app') {
          try {
            await api.saveLastfmConfig(
              $('#settings-lastfm-api-key', modal).value.trim(),
              $('#settings-lastfm-api-secret', modal).value.trim(),
            );
            const config = await api.getLastfmConfig();
            state.lastfmConfig = config;
            state.authConfig = await api.getAuthConfig();
            toast('Ключи Last.fm сохранены в config.toml');
            $('#settings-lastfm-api-secret', modal).value = '';
          } catch (error) {
            toast(error.message, 'error');
          }
          return;
        }
        if (action === 'clear-lastfm-app') {
          if (!confirm('Удалить ключи приложения Last.fm из config.toml?')) return;
          try {
            await api.saveLastfmConfig('', '', true);
            state.lastfmConfig = await api.getLastfmConfig();
            state.authConfig = await api.getAuthConfig();
            toast('Ключи Last.fm удалены');
            closeModal();
            openSettings();
          } catch (error) {
            toast(error.message, 'error');
          }
          return;
        }
        if (action === 'save-scrobbling') {
          // Две отдельные кнопки: не затираем Last.fm пустым полем и наоборот.
          const scope = actionEl.dataset.scope || 'both';
          const body = {};
          if (scope !== 'lastfm') body.listenbrainzToken = $('#settings-listenbrainz', modal).value.trim();
          if (scope !== 'listenbrainz') body.lastfmSessionKey = $('#settings-lastfm-key', modal).value.trim();
          try {
            await api.saveScrobbling(body);
            toast(scope === 'listenbrainz' ? 'Токен ListenBrainz сохранён' : 'Last.fm сохранён');
            const me = await api.getMe();
            state.meSettings = me.settings;
          } catch (error) {
            toast(error.message, 'error');
          }
          return;
        }
        if (action === 'lb-disconnect') {
          if (!confirm('Отключить ListenBrainz? Несинхронизированные скробблы останутся в очереди сервера.')) return;
          try {
            await api.disconnectListenBrainz();
            toast('ListenBrainz отключён');
            const me = await api.getMe();
            state.meSettings = me.settings;
            closeModal();
            openSettings();
          } catch (error) {
            toast(error.message, 'error');
          }
          return;
        }
        if (action === 'create-user') {
          try {
            await api.createUser({
              username: $('#new-user-name', modal).value.trim(),
              password: $('#new-user-password', modal).value,
              displayName: $('#new-user-display', modal).value.trim(),
              isAdmin: $('#new-user-admin', modal).checked,
            });
            toast('Пользователь создан');
            closeModal();
            openSettings();
          } catch (error) {
            toast(error.message, 'error');
          }
          return;
        }
        if (action === 'delete-user') {
          if (!confirm('Удалить пользователя и все его данные?')) return;
          try {
            await api.deleteUser(button.dataset.id);
            toast('Пользователь удалён');
            closeModal();
            openSettings();
          } catch (error) {
            toast(error.message, 'error');
          }
        }
      });
    },
  });
}

// Профиль: YouTube Music, оформление, приглашения (админ) и аккаунт.
// ---------------------------------------------------------------------------

function themePickerHtml() {
  const colorMode = localStorage.getItem('colorMode') || 'dark';
  return `
    <div class="theme-mode-picker">
      <button class="mode-btn ${colorMode === 'dark' ? 'active' : ''}" data-action="color-mode" data-mode="dark">
        ${icon('moon')} Тёмная
      </button>
      <button class="mode-btn ${colorMode === 'light' ? 'active' : ''}" data-action="color-mode" data-mode="light">
        ${icon('sun')} Светлая
      </button>
      <button class="mode-btn ${colorMode === 'auto' ? 'active' : ''}" data-action="color-mode" data-mode="auto">
        ${icon('settings')} Системная
      </button>
    </div>
    <div class="theme-picker">
      ${THEMES.map(
        (theme) => `<button class="theme-swatch ${state.theme === theme.id ? 'active' : ''}" data-action="theme" data-theme="${theme.id}">
          <span class="swatch-dot theme-${theme.id}"></span><span>${theme.name}</span>
        </button>`,
      ).join('')}
      <label class="theme-swatch custom ${HEX_THEME.test(state.theme) ? 'active' : ''}" title="Свой цвет">
        <input type="color" id="theme-custom" value="${HEX_THEME.test(state.theme) ? state.theme : '#c7a6ff'}" aria-label="Свой цвет" />
        <span>Свой цвет</span>
      </label>
    </div>`;
}

function ytmCardHtml(status) {
  const account = status?.account;
  if (status?.connected) {
    return `
      <div class="ytm-account">
        ${account?.photo
          ? `<img class="ytm-avatar" src="${esc(account.photo)}" alt="" referrerpolicy="no-referrer" />`
          : `<span class="ytm-avatar fallback">${icon('person')}</span>`}
        <div class="ytm-account-main">
          <strong>${esc(account?.name || 'Аккаунт YouTube')}</strong>
          <small>${esc(account?.handle || '')}${status.updatedAt ? ` · обновлено ${new Date(status.updatedAt * 1000).toLocaleDateString('ru-RU')}` : ''}</small>
        </div>
        <div class="head-actions">
          <button class="btn glass" data-action="ytm-reconnect">${icon('refresh')} Обновить cookies</button>
          <button class="btn ghost danger" data-action="ytm-disconnect">${icon('logout')} Отключить</button>
        </div>
      </div>`;
  }
  return `
    <form id="ytm-connect-form" class="ytm-connect">
      <ol class="steps">
        <li>Откройте <a class="inline-link" href="https://music.youtube.com" target="_blank" rel="noreferrer">music.youtube.com</a> и войдите в аккаунт.</li>
        <li>Установите расширение <strong>Cookie-Editor</strong> и нажмите <strong>Export → JSON</strong>.</li>
        <li>Вставьте экспорт целиком в поле ниже — сервер сам разберёт формат.</li>
      </ol>
      <label class="field"><span>Cookies music.youtube.com</span>
        <textarea class="input" id="ytm-cookies" rows="5" spellcheck="false" autocomplete="off"
          placeholder='[{"name":"SAPISID","value":"…","domain":".youtube.com"}]  или  SAPISID=…; __Secure-3PAPISID=…'></textarea>
      </label>
      <p class="muted small">Нужны как минимум <code>SAPISID</code> и <code>__Secure-3PAPISID</code>. Cookies шифруются и используются только для вашего профиля.</p>
      <button class="btn primary" type="submit" id="ytm-connect-submit">${icon('check')} Подключить</button>
      <p class="form-error" id="ytm-connect-error" role="alert"></p>
    </form>`;
}

function invitesHtml(invites) {
  return `
    <section class="section glass-card">
      <div class="section-head">
        <div>
          <h2>${icon('ticket')} Приглашения</h2>
          <p class="muted">Код даёт человеку право один раз зарегистрироваться со своим логином и паролем.</p>
        </div>
      </div>
      <form id="invite-form" class="invite-form">
        <label class="field"><span>Заметка</span>
          <input class="input" id="invite-note" placeholder="для кого" maxlength="200" />
        </label>
        <label class="field"><span>Дней действия</span>
          <input class="input" id="invite-days" type="number" min="0" max="365" value="7" />
        </label>
        <label class="field"><span>Использований</span>
          <input class="input" id="invite-uses" type="number" min="0" max="1000" value="1" />
        </label>
        <label class="checkline"><input type="checkbox" id="invite-admin" /> Администратор</label>
        <button class="btn primary" type="submit">${icon('add')} Создать код</button>
      </form>
      <div class="invite-list">
        ${invites.length
          ? invites
              .map(
                (invite) => `<div class="invite-row ${invite.valid ? '' : 'expired'}">
                  <span class="invite-code">${esc(invite.code)}</span>
                  <span class="invite-meta">
                    <small>${esc(invite.note || 'без заметки')} · ${invite.uses}/${invite.maxUses || '∞'} · ${invite.isAdmin ? 'админ' : 'слушатель'}</small>
                    <small>${invite.expiresAt ? `до ${new Date(invite.expiresAt * 1000).toLocaleDateString('ru-RU')}` : 'без срока'}${invite.valid ? '' : ' · недействительно'}</small>
                  </span>
                  <button class="icon-btn" data-action="invite-copy" data-code="${esc(invite.code)}" title="Скопировать ссылку">${icon('link')}</button>
                  <button class="icon-btn" data-action="invite-revoke" data-code="${esc(invite.code)}" title="Отозвать">${icon('delete')}</button>
                </div>`,
              )
              .join('')
          : '<div class="empty-inline">Пока ни одного приглашения</div>'}
      </div>
    </section>`;
}

// ---------------------------------------------------------------------------
// Library hub (mobile tab "Медиатека")
// ---------------------------------------------------------------------------

async function renderLibrary(seq) {
  showLoading();
  const [stats, playlists] = await Promise.all([
    loadStats().catch(() => ({})),
    api.getPlaylists().catch(() => []),
  ]);
  if (seq !== state.renderSeq) return;
  cache.playlists = playlists;

  const tiles = [
    { href: '#/artists', icon: 'person', title: 'Артисты', sub: `${stats.artists || 0} в библиотеке` },
    { href: '#/albums', icon: 'album', title: 'Альбомы', sub: `${stats.albums || 0} в библиотеке` },
    { href: '#/tracks', icon: 'music', title: 'Треки', sub: `${stats.tracks || 0} в библиотеке` },
    { href: '#/playlists', icon: 'playlist', title: 'Плейлисты', sub: `${playlists.length} ${plural(playlists.length, 'подборка', 'подборки', 'подборок')}` },
    { href: '#/favorites', icon: 'heart', title: 'Избранное', sub: 'Треки, которым вы поставили лайк' },
    { href: '#/ytm', icon: 'ytm', title: 'YouTube Music', sub: 'Внешний источник: история, лайки, поиск' },
    { href: '#/live', icon: 'radio', title: 'Live', sub: 'Персональный поток без повторов' },
    { href: '#/stats', icon: 'chart', title: 'Статистика', sub: 'Часы, артисты и история' },
  ];

  $('#view').innerHTML = `
    <div class="page library-page">
      <header class="page-head">
        <div>
          <span class="eyebrow">Коллекция</span>
          <h1>Медиатека</h1>
          <p class="muted">${stats.tracks || 0} ${plural(stats.tracks || 0, 'трек', 'трека', 'треков')} · ${formatBytes(stats.sizeBytes || 0)}</p>
        </div>
        <div class="head-actions">
          <button class="btn glass" data-action="shuffle-library">${icon('shuffle')} Перемешать всё</button>
        </div>
      </header>
      <div class="library-grid">
        ${tiles
          .map(
            (tile) => `<a class="library-tile" href="${tile.href}">
              <span class="tile-icon">${icon(tile.icon)}</span>
              <span class="tile-main"><strong>${tile.title}</strong><small>${esc(tile.sub)}</small></span>
              <span class="tile-arrow">${icon('next')}</span>
            </a>`,
          )
          .join('')}
      </div>
    </div>`;
}

const PROFILE_TABS = [
  { id: 'account', label: 'Аккаунт', icon: 'person' },
  { id: 'design', label: 'Оформление', icon: 'palette' },
  { id: 'ytm', label: 'YouTube Music', icon: 'ytm' },
  { id: 'invites', label: 'Приглашения', icon: 'ticket', admin: true },
];

function profileTabsHtml(active, isAdmin) {
  const tabs = PROFILE_TABS.filter((tab) => !tab.admin || isAdmin);
  return `<nav class="subnav" aria-label="Разделы профиля">
    ${tabs
      .map(
        (tab) => `<a class="subnav-item ${tab.id === active ? 'active' : ''}"
          href="#/profile?tab=${tab.id}">${icon(tab.icon)} ${tab.label}</a>`,
      )
      .join('')}
  </nav>`;
}

async function renderProfile(seq, params = new URLSearchParams()) {
  showLoading();
  const isAdmin = !!state.me?.isAdmin;
  const tabs = PROFILE_TABS.filter((tab) => !tab.admin || isAdmin);
  const requested = params.get('tab') || 'account';
  const tab = tabs.some((item) => item.id === requested) ? requested : 'account';
  const [ytmStatus, invites] = await Promise.all([
    tab === 'ytm' ? api.getYtmStatus().catch(() => ({ connected: false, account: null })) : Promise.resolve(state.ytmStatus),
    tab === 'invites' && isAdmin ? api.listInvites().catch(() => []) : Promise.resolve([]),
  ]);
  if (seq !== state.renderSeq) return;
  if (tab === 'ytm') state.ytmStatus = ytmStatus;

  const accountCard = `
    <section class="section glass-card">
      <div class="section-head">
        <div>
          <h2>${icon('person')} Учётная запись</h2>
          <p class="muted">Данные профиля, пароль и выход с текущего устройства.</p>
        </div>
      </div>
      <dl class="settings-list">
        <div class="settings-row"><dt>Имя</dt><dd>${esc(displayName())}</dd></div>
        <div class="settings-row"><dt>Логин</dt><dd>@${esc(state.me?.username || '')}</dd></div>
        <div class="settings-row"><dt>Роль</dt><dd>${isAdmin ? 'администратор' : 'слушатель'}</dd></div>
      </dl>
      <div class="card-actions">
        <button class="btn primary" data-action="open-settings">${icon('settings')} Изменить данные</button>
        <button class="btn ghost danger" data-action="logout">${icon('logout')} Выйти</button>
      </div>
    </section>`;

  const designCard = `
    <section class="section glass-card">
      <h2>${icon('palette')} Тема</h2>
      <p class="muted small">Тема сохраняется в аккаунте и применяется на всех устройствах.</p>
      ${themePickerHtml()}
    </section>
    <section class="section glass-card">
      <h2>${icon('expand')} Плотность</h2>
      <p class="muted small">Сколько строк и обложек помещается на экране.</p>
      <div class="theme-mode-picker">
        ${DENSITIES.map(
          (item) =>
            `<button class="mode-btn ${(state.density || 'default') === item.id ? 'active' : ''}" data-action="density" data-value="${item.id}">${item.name}</button>`,
        ).join('')}
      </div>
    </section>`;

  const ytmCard = `
    <section class="section glass-card">
      <div class="section-head">
        <div>
          <h2>${icon('ytm')} YouTube Music</h2>
          <p class="muted">Cookies хранятся зашифрованными и используются только для вашего профиля: поиск, лайки и прослушивание.</p>
        </div>
        <span class="status-chip ${ytmStatus?.connected ? 'on' : ''}">${ytmStatus?.connected ? 'подключено' : 'не подключено'}</span>
      </div>
      ${ytmCardHtml(ytmStatus || { connected: false, account: null })}
    </section>`;

  $('#view').innerHTML = `
    <div class="page profile-page">
      <header class="page-head">
        <div class="profile-identity">
          ${avatarHtml(displayName(), 'user-avatar xl')}
          <div>
            <span class="eyebrow">Профиль</span>
            <h1>${esc(displayName())}</h1>
            <p class="muted">@${esc(state.me?.username || '')}${isAdmin ? ' · администратор' : ''}</p>
          </div>
        </div>
      </header>

      ${profileTabsHtml(tab, isAdmin)}

      ${tab === 'account' ? accountCard : ''}
      ${tab === 'design' ? designCard : ''}
      ${tab === 'ytm' ? ytmCard : ''}
      ${tab === 'invites' && isAdmin ? invitesHtml(invites) : ''}
    </div>`;

  const connectForm = $('#ytm-connect-form');
  connectForm?.addEventListener('submit', async (event) => {
    event.preventDefault();
    const button = $('#ytm-connect-submit');
    const errorBox = $('#ytm-connect-error');
    const cookies = $('#ytm-cookies').value.trim();
    errorBox.textContent = '';
    if (!cookies) {
      errorBox.textContent = 'Вставьте cookies';
      return;
    }
    button.disabled = true;
    try {
      await api.connectYtm(cookies);
      toast('YouTube Music подключён');
      route();
    } catch (error) {
      errorBox.textContent = error.message || 'Не удалось подключить';
    } finally {
      button.disabled = false;
    }
  });

  const inviteForm = $('#invite-form');
  inviteForm?.addEventListener('submit', async (event) => {
    event.preventDefault();
    try {
      const invite = await api.createInvite({
        note: $('#invite-note').value.trim(),
        expiresInDays: Number($('#invite-days').value || 0),
        maxUses: Number($('#invite-uses').value || 0),
        isAdmin: $('#invite-admin').checked,
      });
      await navigator.clipboard?.writeText(api.inviteLink(invite.code)).catch(() => {});
      toast('Код создан, ссылка скопирована');
      route();
    } catch (error) {
      toast(error.message, 'error');
    }
  });

  // Preview while the picker moves, persist once it is released.
  $('#theme-custom')?.addEventListener('input', (event) => applyTheme(event.target.value));
  $('#theme-custom')?.addEventListener('change', async (event) => {
    await saveTheme(event.target.value);
    route();
  });
}

// ---------------------------------------------------------------------------
// YouTube Music
// ---------------------------------------------------------------------------

async function renderYtm(seq) {
  showLoading();
  const status = state.ytmStatus || (await api.getYtmStatus().catch(() => null));
  if (seq !== state.renderSeq) return;
  state.ytmStatus = status;

  if (!status?.connected) {
    $('#view').innerHTML = `
      <div class="page ytm-page">
        <header class="page-head">
          <div><span class="eyebrow">Источник</span><h1>YouTube Music</h1></div>
        </header>
        <section class="section glass-card empty-state">
          <span class="empty-icon">${icon('ytm')}</span>
          <h2>Подключите свой аккаунт</h2>
          <p class="muted">Поиск и лайки YouTube Music будут доступны только вам. Подключение занимает минуту.</p>
          <a class="btn primary" href="#/profile?tab=ytm">${icon('settings')} Перейти в профиль</a>
        </section>
      </div>`;
    return;
  }

  state.ytmLists = { history: [], liked: [], search: [], ...(state.ytmLists || {}) };

  const ytmCover = (track) =>
    `<img src="${api.coverUrl(track.coverArt || track.id, 320)}" alt="" loading="lazy" decoding="async" />`;

  // Полка карточек — как в YouTube Music: обложка, название, исполнитель.
  const ytmShelf = (tracks, list) => `
    <div class="ytm-shelf">
      ${tracks
        .map(
          (track, index) => `
        <article class="ytm-card" data-action="play-ytm-row" data-list="${list}" data-index="${index}" tabindex="0" role="button" aria-label="Играть: ${esc(track.title)}">
          <div class="ytm-card-art">
            ${ytmCover(track)}
            <span class="ytm-source-badge">YT</span>
            <span class="ytm-card-play">${icon('play')}</span>
          </div>
          <p class="ytm-card-title">${esc(track.title)}</p>
          <p class="ytm-card-sub">${esc(track.artist || '')}</p>
        </article>`,
        )
        .join('')}
    </div>`;

  // Результаты — строками, как в ленте YouTube Music.
  const ytmRows = (tracks, list) => `
    <div class="ytm-rows">
      ${tracks
        .map(
          (track, index) => `
        <div class="ytm-row" data-action="play-ytm-row" data-list="${list}" data-index="${index}" tabindex="0" role="button">
          <span class="ytm-row-index">${index + 1}</span>
          <span class="ytm-row-art">${ytmCover(track)}</span>
          <span class="ytm-row-text">
            <span class="ytm-row-title">${esc(track.title)}</span>
            <span class="ytm-row-sub">${esc([track.artist, track.album].filter(Boolean).join(' · '))}</span>
          </span>
          <span class="ytm-source-badge">YT</span>
          <span class="ytm-row-time">${formatTime(track.duration)}</span>
          <button class="icon-btn" data-action="ytm-radio" data-list="${list}" data-index="${index}" title="Радио по треку: похожие песни">${icon('radio')}</button>
          <button class="icon-btn" data-action="ytm-queue-one" data-list="${list}" data-index="${index}" title="В очередь">${icon('queue')}</button>
        </div>`,
        )
        .join('')}
    </div>`;

  $('#view').innerHTML = `
    <div class="page ytm-page">
      <header class="page-head ytm-head">
        <div>
          <span class="eyebrow">Источник</span>
          <h1>YouTube Music</h1>
          <p class="muted">${esc(status.account?.name || 'Подключено')}${status.account?.handle ? ` · ${esc(status.account.handle)}` : ''}</p>
        </div>
        <div class="head-actions">
          <button class="icon-btn" data-action="ytm-refresh" title="Обновить данные">${icon('refresh')}</button>
          <button class="btn tonal" data-action="ytm-sync-likes">${icon('heart')} Синхронизировать лайки</button>
          <button class="btn tonal" data-action="ytm-liked">${icon('heart')} Обновить лайки</button>
        </div>
      </header>

      <div class="ytm-toolbar">
        <form id="ytm-search-form" class="ytm-searchbar">
          <label class="ytm-search-field">
            ${icon('search')}
            <input id="ytm-search-input" type="search" placeholder="Поиск треков, артистов, альбомов" enterkeyhint="search" autocomplete="off" />
          </label>
          <button class="icon-btn ytm-search-submit" type="submit" title="Искать">${icon('search')}</button>
        </form>

        <div class="chip-row ytm-chips">
          ${[
            ['Новинки', 'новинки музыка 2026'],
            ['Хиты', 'популярные песни'],
            ['Русское', 'русская музыка'],
            ['Электроника', 'electronic mix'],
            ['Лоу-фай', 'lofi beats'],
            ['Рок', 'rock classics'],
            ['Джаз', 'jazz standards'],
          ]
            .map(
              ([label, query]) =>
                `<button class="chip-btn" data-action="ytm-preset" data-query="${esc(query)}">${label}</button>`,
            )
            .join('')}
        </div>
      </div>

      <section class="section" id="ytm-results" hidden></section>

      <section class="section ytm-shelf-section" id="ytm-history-section" hidden>
        <div class="shelf-head">
          <div>
            <h2>Недавно слушали</h2>
            <p class="muted">Вернитесь к тому, что уже искали или слушали</p>
          </div>
          <div class="head-actions">
            <button class="icon-btn" data-action="ytm-queue-all" data-list="history" title="В очередь">${icon('queue')}</button>
            <button class="btn tonal" data-action="ytm-play-all" data-list="history">${icon('play')} Слушать все</button>
          </div>
        </div>
        <div id="ytm-history"></div>
      </section>

      <section class="section ytm-shelf-section" id="ytm-liked-section" hidden>
        <div class="shelf-head">
          <div>
            <h2>С YouTube Music</h2>
            <p class="muted">Треки, которым вы поставили лайк в YouTube Music</p>
          </div>
          <div class="head-actions">
            <button class="icon-btn" data-action="ytm-queue-all" data-list="liked" title="В очередь">${icon('queue')}</button>
            <button class="btn tonal" data-action="ytm-play-all" data-list="liked">${icon('play')} Слушать все</button>
          </div>
        </div>
        <div id="ytm-liked"></div>
      </section>

      <section class="section" id="ytm-empty" hidden>
        <div class="empty-state">
          <span class="empty-icon">${icon('ytm')}</span>
          <h2>Пока пусто</h2>
          <p>Найдите трек через поиск выше — он появится здесь и на главной.</p>
        </div>
      </section>
    </div>`;

  const form = $('#ytm-search-form');
  const input = $('#ytm-search-input');
  const results = $('#ytm-results');

  const emptyEl = $('#ytm-empty');

  const renderShelf = (sectionSelector, list, tracks) => {
    const section = $(sectionSelector);
    if (!section) return;
    state.ytmLists[list] = tracks;
    const host = section.querySelector('div[id]');
    if (!host) return;
    if (!tracks.length) {
      section.hidden = true;
      host.innerHTML = '';
      return;
    }
    section.hidden = false;
    host.innerHTML = ytmShelf(tracks, list);
  };

  const renderResults = (tracks, query = '') => {
    state.ytmLists.search = tracks;
    results.hidden = false;
    results.innerHTML = tracks.length
      ? `<div class="shelf-head">
          <div>
            <h2>Результаты поиска</h2>
            <p class="muted">${query ? `По запросу «${esc(query)}» · ` : ''}поток с YouTube, файл в библиотеку не скачивается</p>
          </div>
          <div class="head-actions">
            <span class="count-pill">${tracks.length} ${plural(tracks.length, 'трек', 'трека', 'треков')}</span>
            <button class="icon-btn" data-action="ytm-queue-all" data-list="search" title="В очередь">${icon('queue')}</button>
            <button class="btn tonal" data-action="ytm-play-all" data-list="search">${icon('play')} Слушать все</button>
          </div>
        </div>${ytmRows(tracks, 'search')}`
      : `<div class="empty-inline">Ничего не найдено${query ? ` по запросу «${esc(query)}»` : ''}</div>`;
    if (emptyEl) emptyEl.hidden = true;
  };

  // История и лайки перезапрашиваются при входе на вкладку, по кнопке
  // «Обновить» и когда вкладка снова становится видимой.
  const reload = async ({ likes = true } = {}) => {
    const [history, liked] = await Promise.allSettled([
      api.ytmHistory(40),
      likes ? api.ytmLiked(50) : Promise.resolve(null),
    ]);
    if (seq !== state.renderSeq) return;

    if (history.status === 'fulfilled') {
      renderShelf('#ytm-history-section', 'history', history.value);
    }
    if (liked.status === 'fulfilled' && liked.value) {
      renderShelf('#ytm-liked-section', 'liked', liked.value);
    }

    const nothing =
      !(state.ytmLists.history || []).length && !(state.ytmLists.liked || []).length;
    if (emptyEl) emptyEl.hidden = !nothing;

    const failed = [history, liked].find((job) => job.status === 'rejected');
    if (failed && (failed.reason?.status ?? 0) >= 500) {
      toast(`YouTube Music не ответил: ${failed.reason.message}`, 'warn');
    }
  };

  state.ytmPage = { renderShelf, renderResults, reload };

  const search = async () => {
    const query = input.value.trim();
    if (!query) return;
    results.hidden = false;
    results.innerHTML = `<div class="skel-rows">${'<div class="skeleton skeleton-line"></div>'.repeat(5)}</div>`;
    try {
      const tracks = await api.ytmSearch(query);
      if (seq !== state.renderSeq) return;
      renderResults(tracks, query);
    } catch (error) {
      if (handleAuthError(error)) return;
      results.innerHTML = `<div class="empty-inline">${esc(error.message)} <button class="btn ghost" data-action="ytm-retry">${icon('refresh')} Повторить</button></div>`;
    }
  };

  form.addEventListener('submit', (event) => {
    event.preventDefault();
    search();
  });

  let timer;
  input.addEventListener('input', () => {
    clearTimeout(timer);
    timer = setTimeout(() => {
      if (input.value.trim().length >= 2) search();
    }, 500);
  });

  // Главная вкладки: история из локальной БД + лайки из YouTube.
  reload();
}

// ---------------------------------------------------------------------------
// Global actions
// ---------------------------------------------------------------------------

document.addEventListener('click', async (event) => {
  const actionEl = event.target.closest('[data-action]');
  if (!actionEl) return;
  const action = actionEl.dataset.action;

  if (action === 'open') {
    location.hash = actionEl.dataset.href;
    return;
  }
  if (action === 'play-row') {
    const index = Number(actionEl.dataset.index);
    if (event.target.closest('[data-action="like"], [data-action="dislike"], [data-action="add-to-playlist"]')) return;
    setLiveMode(false);
    await player.playTracks(state.currentTracks, index);
    return;
  }
  if (action === 'play-list-row') {
    const index = Number(actionEl.dataset.index);
    if (event.target.closest('[data-action="like"], [data-action="dislike"], [data-action="add-to-playlist"]')) return;
    const list = state.lists?.[actionEl.dataset.list];
    if (!list?.length) return;
    setLiveMode(false);
    await player.playTracks(list, index);
    return;
  }
  if (action === 'play-ytm-row') {
    const index = Number(actionEl.dataset.index);
    if (event.target.closest('[data-action="like"], [data-action="dislike"], [data-action="add-to-playlist"], [data-action="ytm-radio"]')) return;
    const list = state.ytmLists?.[actionEl.dataset.list];
    if (!list?.length) return;
    setLiveMode(false);
    await player.playTracks(list, index);
    return;
  }
  if (action === 'ytm-radio') {
    const list = state.ytmLists?.[actionEl.dataset.list];
    const track = list?.[Number(actionEl.dataset.index)];
    if (!track?.id?.startsWith('ytm-')) return;
    toast(`Строю радио по «${track.title}»…`);
    try {
      const tracks = await api.ytmRadio(track.id.slice(4));
      if (!tracks.length) return toast('Радио пустое — YouTube не ответил', 'warn');
      setLiveMode(false);
      await player.playTracks(tracks, 0);
      toast(`Радио по «${track.title}»: ${tracks.length} трек(ов)`);
    } catch (error) {
      toast('Радио не построилось — проверьте YouTube Music в профиле', 'warn');
    }
    return;
  }
  if (action === 'ytm-queue-one') {
    const list = state.ytmLists?.[actionEl.dataset.list];
    const track = list?.[Number(actionEl.dataset.index)];
    if (!track) return;
    player.enqueue([track]);
    toast(`«${track.title}» в очереди`);
    return;
  }
  if (action === 'ytm-play-all' || action === 'ytm-queue-all') {
    const list = state.ytmLists?.[actionEl.dataset.list];
    if (!list?.length) return toast('Список пуст', 'warn');
    if (action === 'ytm-play-all') {
      setLiveMode(false);
      await player.playTracks(list, 0);
    } else {
      const added = player.enqueue(list);
      toast(`В очередь добавлено: ${added}`);
    }
    return;
  }
  if (action === 'ytm-retry') {
    $('#ytm-search-form')?.requestSubmit();
    return;
  }
  if (action === 'play-all') {
    if (!state.currentTracks.length) return toast('Список пуст', 'warn');
    setLiveMode(false);
    await player.playTracks(state.currentTracks, 0);
    return;
  }
  if (action === 'shuffle-all') {
    if (!state.currentTracks.length) return toast('Список пуст', 'warn');
    setLiveMode(false);
    await player.playTracks(state.currentTracks, 0, { shuffle: true });
    return;
  }
  if (action === 'shuffle-library') {
    const tracks = await loadAllTracks();
    state.currentTracks = tracks;
    await player.playTracks(tracks, 0, { shuffle: true });
    return;
  }
  if (action === 'start-live') {
    await startLive();
    return;
  }
  if (action === 'play-mix') {
    await playMix(Number(actionEl.dataset.index));
    return;
  }
  if (action === 'open-settings') {
    await openSettings();
    return;
  }
  if (action === 'theme') {
    await saveTheme(actionEl.dataset.theme);
    $$('[data-action="theme"]').forEach((item) =>
      item.classList.toggle('active', item.dataset.theme === state.theme),
    );
    return;
  }
  if (action === 'color-mode') {
    const mode = actionEl.dataset.mode;
    localStorage.setItem('colorMode', mode);
    applyColorMode(mode);
    $$('[data-action="color-mode"]').forEach((item) =>
      item.classList.toggle('active', item.dataset.mode === mode),
    );
    toast(`Режим: ${mode === 'dark' ? 'тёмный' : mode === 'light' ? 'светлый' : 'системный'}`);
    return;
  }
  if (action === 'toggle-password') {
    const input = document.getElementById(actionEl.dataset.target);
    if (!input) return;
    const show = input.type === 'password';
    input.type = show ? 'text' : 'password';
    actionEl.innerHTML = icon(show ? 'eyeOff' : 'eye');
    actionEl.setAttribute('aria-label', show ? 'Скрыть пароль' : 'Показать пароль');
    return;
  }
  if (action === 'density') {
    const value = actionEl.dataset.value;
    applyDensity(value);
    $$('[data-action="density"]').forEach((item) =>
      item.classList.toggle('active', item.dataset.value === value),
    );
    return;
  }
  if (action === 'logout') {
    await api.logout().catch(() => {});
    location.reload();
    return;
  }
  if (action === 'ytm-disconnect') {
    if (!confirm('Отключить YouTube Music? Cookies и скачанный кэш этого профиля будут удалены.')) return;
    try {
      await api.disconnectYtm();
      state.ytmStatus = { connected: false, account: null };
      toast('YouTube Music отключён');
      route();
    } catch (error) {
      toast(error.message, 'error');
    }
    return;
  }
  if (action === 'ytm-reconnect') {
    state.ytmStatus = { connected: false, account: null };
    $('#view').innerHTML = '';
    route();
    return;
  }
  if (action === 'run-search') {
    runPageSearch(actionEl.dataset.query || '');
    return;
  }
  if (action === 'clear-searches') {
    localStorage.removeItem(SEARCH_HISTORY_KEY);
    route();
    return;
  }
  if (action === 'ytm-preset') {
    const query = actionEl.dataset.query || '';
    if (!query) return;
    const results = $('#ytm-results');
    if (results) {
      results.hidden = false;
      results.innerHTML = `<div class="empty-inline">Ищу «${esc(query)}»…</div>`;
    }
    try {
      const tracks = await api.ytmSearch(query);
      if (state.ytmPage) {
        state.ytmPage.renderResults(tracks, query);
      } else if (results) {
        results.innerHTML = tracks.length
          ? `<div class="section-head"><h2>${icon('search')} ${esc(query)}</h2><span class="muted small">${tracks.length}</span></div>${trackList(
              tracks,
              { showCover: true, rowAction: 'play-ytm-row', rowList: 'search' },
            )}`
          : `<div class="empty-inline">Ничего не найдено</div>`;
      }
    } catch (error) {
      if (handleAuthError(error)) return;
      if (results) results.innerHTML = `<div class="empty-inline">${esc(error.message)}</div>`;
    }
    return;
  }
  if (action === 'ytm-liked') {
    const host = $('#ytm-liked');
    if (host) host.innerHTML = `<div class="empty-inline">Загружаю лайки…</div>`;
    try {
      const tracks = await api.ytmLiked(200);
      if (state.ytmPage) {
        state.ytmPage.renderShelf('#ytm-liked-section', 'liked', tracks);
      }
      if (!tracks.length) toast('В YouTube Music пока нет лайков', 'warn');
      else toast(`Лайков: ${tracks.length}`);
    } catch (error) {
      if (handleAuthError(error)) return;
      if (host) host.innerHTML = `<div class="empty-inline">${esc(error.message)}</div>`;
    }
    return;
  }
  if (action === 'ytm-refresh') {
    if (state.ytmPage) await state.ytmPage.reload();
    else route();
    toast('Данные обновлены');
    return;
  }
  if (action === 'ytm-sync-likes') {
    const button = actionEl;
    if (button) button.disabled = true;
    try {
      const result = await api.syncYtmLikes();
      cache.favorites = null;
      cache.ratings = null;
      cache.meStats = null;
      if (state.ytmPage) await state.ytmPage.reload({ likes: true });
      if (location.hash.startsWith('#/favorites')) route();
      const parts = [`на YouTube: ${result.likedOnYouTube ?? 0}`, `в избранное: ${result.addedLocal || 0}`];
      if (result.removedLocal) parts.push(`убрано из избранного: ${result.removedLocal}`);
      parts.push(`в YouTube: ${result.addedYouTube || 0}`);
      if (result.removedYouTube) parts.push(`снято в YouTube: ${result.removedYouTube}`);
      if (result.failed) parts.push(`не удалось: ${result.failed}`);
      toast(`Лайки синхронизированы · ${parts.join(' · ')}`);
    } catch (error) {
      if (!handleAuthError(error)) toast(error.message, 'error');
    } finally {
      if (button?.isConnected) button.disabled = false;
    }
    return;
  }
  if (action === 'invite-copy') {
    await navigator.clipboard?.writeText(api.inviteLink(actionEl.dataset.code)).catch(() => {});
    toast('Ссылка скопирована');
    return;
  }
  if (action === 'invite-revoke') {
    if (!confirm('Отозвать приглашение?')) return;
    try {
      await api.revokeInvite(actionEl.dataset.code);
      toast('Приглашение отозвано');
      route();
    } catch (error) {
      toast(error.message, 'error');
    }
    return;
  }
  if (action === 'play-album') {
    event.stopPropagation();
    setLiveMode(false);
    await playAlbumById(actionEl.dataset.id);
    return;
  }
  if (action === 'play-artist') {
    setLiveMode(false);
    await playArtistById(actionEl.dataset.id, false);
    return;
  }
  if (action === 'shuffle-artist') {
    setLiveMode(false);
    await playArtistById(actionEl.dataset.id, true);
    return;
  }
  if (action === 'like') {
    event.stopPropagation();
    await toggleLike(actionEl.dataset.id);
    return;
  }
  if (action === 'like-current') {
    if (player.track) await toggleLike(player.track.id);
    renderNowPlaying();
    return;
  }
  if (action === 'dislike') {
    event.stopPropagation();
    await toggleDislike(actionEl.dataset.id);
    return;
  }
  if (action === 'dislike-current') {
    if (player.track) await toggleDislike(player.track.id);
    renderNowPlaying();
    return;
  }
  if (action === 'add-to-playlist') {
    event.stopPropagation();
    await openAddToPlaylist(actionEl.dataset.id);
    return;
  }
  if (action === 'remove-from-playlist') {
    event.stopPropagation();
    try {
      await api.removeFromPlaylist(actionEl.dataset.playlist, Number(actionEl.dataset.index));
      toast('Трек убран из плейлиста');
      route();
    } catch (error) {
      toast(error.message, 'error');
    }
    return;
  }
  if (action === 'resume') {
    if (!player.track) {
      if (state.currentTracks.length) await player.playTracks(state.currentTracks, 0);
    } else {
      player.clearRestored();
      await player.toggle();
    }
    if (location.hash.startsWith('#/home')) route();
    return;
  }
  if (action === 'toggle') {
    if (!player.track && state.currentTracks.length) await player.playTracks(state.currentTracks, 0);
    else await player.toggle();
    return;
  }
  if (action === 'prev') return player.previous();
  if (action === 'next') return player.next();
  if (action === 'shuffle') return player.toggleShuffle();
  if (action === 'repeat') return player.cycleRepeat();
  if (action === 'mute') return player.toggleMute();
  if (action === 'nowplaying') return openNowPlaying(state.npTab);
  if (action === 'open-lyrics') return openNowPlaying('lyrics');
  if (action === 'open-eq') return openNowPlaying('eq');
  if (action === 'open-queue') return openNowPlaying('queue');
  if (action === 'close-np') return closeNowPlaying();
  if (action === 'jump-album') {
    if (player.track?.albumId) {
      closeNowPlaying();
      location.hash = `#/album/${player.track.albumId}`;
    }
    return;
  }
  if (action === 'play-queue') {
    setLiveMode(false);
    await player.playAt(Number(actionEl.dataset.index));
    return;
  }
  if (action === 'new-playlist') {
    event.preventDefault();
    return createPlaylistFlow();
  }
  if (action === 'delete-playlist') {
    if (!confirm('Удалить этот плейлист?')) return;
    await api.deletePlaylist(actionEl.dataset.id);
    toast('Плейлист удалён');
    cache.playlists = null;
    location.hash = '#/playlists';
    return;
  }
  if (action === 'reload') return route();
  if (action === 'reset-eq') {
    player.resetEq();
    renderEqPanel($('#np-panel'));
    return;
  }
  if (action === 'refresh-lyrics') {
    if (!player.track) return;
    state.lyricsRefresh = true;
    state.lyricsTrackId = null;
    renderLyricsPanel($('#np-panel'), player.track);
    return;
  }
});

// Now playing tabs / EQ inputs
$('#np').addEventListener('click', (event) => {
  const tab = event.target.closest('[data-np-tab]');
  if (tab) setNpTab(tab.dataset.npTab);

  const preset = event.target.closest('[data-eq-preset]');
  if (preset) {
    player.applyEqPreset(preset.dataset.eqPreset);
    renderEqPanel($('#np-panel'));
  }
});

$('#np').addEventListener('input', (event) => {
  if (event.target.id === 'np-seek') {
    player.seekTo(Number(event.target.value));
    updateTimeUi();
    return;
  }
  if (event.target.id === 'np-volume') {
    player.setVolume(Number(event.target.value));
    updateVolumeUi();
    return;
  }
});

$('#np').addEventListener('change', (event) => {
  if (event.target.id === 'eq-enabled') {
    player.setEqEnabled(event.target.checked);
    $('.eq')?.classList.toggle('disabled', !event.target.checked);
  }
});

// Seek / volume
$('#seek').addEventListener('input', (event) => {
  player.seekTo(Number(event.target.value));
  updateTimeUi();
});
$('#volume').addEventListener('input', (event) => {
  player.setVolume(Number(event.target.value));
  updateVolumeUi();
});

// Колесо мыши над регулятором громкости — как в десктопных плеерах.
// Делегирование на document, потому что панель «сейчас играет» перерисовывается.
document.addEventListener(
  'wheel',
  (event) => {
    const zone = event.target.closest?.('.volume, .np-volume');
    if (!zone || event.ctrlKey || event.metaKey) return;
    event.preventDefault();
    const step = event.deltaY < 0 ? 5 : -5;
    const next = Math.min(100, Math.max(0, player.volumePercent + step));
    if (next === player.volumePercent) return;
    player.setVolume(next);
    const slider = zone.querySelector('input[type="range"]');
    if (slider) slider.value = String(next);
    updateVolumeUi();
  },
  { passive: false },
);

// Карточки и строки YouTube Music открываются с клавиатуры.
document.addEventListener('keydown', (event) => {
  if (event.key !== 'Enter') return;
  const zone = event.target.closest?.('.ytm-card, .ytm-row');
  if (!zone) return;
  event.preventDefault();
  zone.click();
});

// Keyboard
document.addEventListener('keydown', (event) => {
  const typing = ['INPUT', 'TEXTAREA'].includes(document.activeElement?.tagName);

  if (event.code === 'Space' && !typing && player.track) {
    event.preventDefault();
    player.toggle();
  }
  if (event.key === 'ArrowRight' && !typing && event.shiftKey) player.seekBy(5);
  if (event.key === 'ArrowLeft' && !typing && event.shiftKey) player.seekBy(-5);
  
  // Новые хоткеи
  if (!typing) {
    // L → лайк текущего трека
    if (event.key.toLowerCase() === 'l' && player.track) {
      event.preventDefault();
      toggleLike(player.track.id);
    }
    // N → следующий трек
    if (event.key.toLowerCase() === 'n') {
      event.preventDefault();
      player.next();
    }
    // P → предыдущий трек (только если не Ctrl+P для печати)
    if (event.key.toLowerCase() === 'p' && !event.ctrlKey && !event.metaKey) {
      event.preventDefault();
      player.previous();
    }
    // M → mute/unmute
    if (event.key.toLowerCase() === 'm') {
      event.preventDefault();
      player.toggleMute();
    }
    // S → shuffle
    if (event.key.toLowerCase() === 's') {
      event.preventDefault();
      player.toggleShuffle();
    }
    // R → repeat
    if (event.key.toLowerCase() === 'r') {
      event.preventDefault();
      player.cycleRepeat();
    }
    // ? → справка по горячим клавишам
    if (event.key === '?') {
      event.preventDefault();
      openHotkeysModal();
    }
  }
  
  if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'k') {
    event.preventDefault();
    $('#search-input').focus();
  }
  if (event.key === 'Escape') {
    if ($('#modal-root').innerHTML) closeModal();
    else closeNowPlaying();
  }
});

// Touch gestures (mobile)
let touchStartY = 0;
let touchStartX = 0;
let touchStartTime = 0;

// Swipe up on playerbar → open Now Playing
$('#playerbar').addEventListener('touchstart', (e) => {
  touchStartY = e.touches[0].clientY;
  touchStartX = e.touches[0].clientX;
  touchStartTime = Date.now();
});

$('#playerbar').addEventListener('touchend', (e) => {
  const touchEndY = e.changedTouches[0].clientY;
  const touchEndX = e.changedTouches[0].clientX;
  const deltaY = touchStartY - touchEndY;
  const deltaX = Math.abs(touchEndX - touchStartX);
  const deltaTime = Date.now() - touchStartTime;
  
  // Вертикальный свайп вверх (минимум 80px, не более 300ms, горизонтальное смещение < 50px)
  if (deltaY > 80 && deltaTime < 300 && deltaX < 50) {
    e.preventDefault();
    openNowPlaying(state.npTab || 'lyrics');
  }
});

// Swipe down on Now Playing sheet → close
const npSheet = $('.np-sheet');
if (npSheet) {
  npSheet.addEventListener('touchstart', (e) => {
    // Только если свайп начинается с верхней части (не на контроле seek/eq)
    if (e.target.closest('.np-seek-bar, .eq-band, input[type="range"]')) return;
    touchStartY = e.touches[0].clientY;
    touchStartX = e.touches[0].clientX;
    touchStartTime = Date.now();
  });

  npSheet.addEventListener('touchend', (e) => {
    const touchEndY = e.changedTouches[0].clientY;
    const touchEndX = e.changedTouches[0].clientX;
    const deltaY = touchEndY - touchStartY;
    const deltaX = Math.abs(touchEndX - touchStartX);
    const deltaTime = Date.now() - touchStartTime;
    
    // Вертикальный свайп вниз (минимум 100px, не более 300ms)
    if (deltaY > 100 && deltaTime < 300 && deltaX < 50) {
      e.preventDefault();
      closeNowPlaying();
    }
  });
}

// Double-tap on cover → like
let lastTapTime = 0;
let lastTapTarget = null;

$('#pb-cover').addEventListener('touchend', (e) => {
  const now = Date.now();
  const target = e.target;
  
  if (now - lastTapTime < 300 && target === lastTapTarget) {
    e.preventDefault();
    if (player.track) {
      toggleLike(player.track.id);
      // Визуальная обратная связь
      const cover = $('#pb-cover');
      cover.style.transform = 'scale(0.92)';
      setTimeout(() => {
        cover.style.transform = '';
      }, 150);
    }
    lastTapTime = 0;
    lastTapTarget = null;
  } else {
    lastTapTime = now;
    lastTapTarget = target;
  }
});

// --- Эквалайзер: собственный вертикальный слайдер -------------------------
// Нативный vertical range в Firefox рисуется как попало и не тянется пальцем,
// поэтому ползунок считаем сами: pointerdown/move по треку → дБ от -12 до +12.

let eqDrag = null;

function eqValueFromPointer(trackEl, clientY) {
  const rect = trackEl.getBoundingClientRect();
  const ratio = Math.min(1, Math.max(0, (clientY - rect.top) / rect.height));
  return Math.round(12 - ratio * 24);
}

function paintEqBand(trackEl, value) {
  const index = Number(trackEl.dataset.eqBand);
  const pct = ((12 - value) / 24) * 100;
  const thumb = trackEl.querySelector('.eq-thumb');
  const fill = trackEl.querySelector('.eq-fill');
  if (thumb) thumb.style.top = `${pct}%`;
  if (fill) {
    fill.style.top = `${Math.min(pct, 50)}%`;
    fill.style.height = `${Math.abs(50 - pct)}%`;
  }
  trackEl.setAttribute('aria-valuenow', String(value));
  const label = $(`#eq-val-${index}`);
  if (label) label.textContent = `${value > 0 ? '+' : ''}${value}`;
}

function applyEqValue(trackEl, value, final) {
  const index = Number(trackEl.dataset.eqBand);
  paintEqBand(trackEl, value);
  player.eqState.gains[index] = value;
  player.setEqGain(index, value);
  if (final) {
    player.eqState.preset = 'custom';
    $$('.eq-presets .chip-btn').forEach((button) =>
      button.classList.toggle('active', button.dataset.eqPreset === 'custom'),
    );
  }
}

document.addEventListener('pointerdown', (event) => {
  const trackEl = event.target.closest('.eq-track');
  if (!trackEl) return;
  event.preventDefault();
  eqDrag = { el: trackEl, value: eqValueFromPointer(trackEl, event.clientY) };
  trackEl.setPointerCapture?.(event.pointerId);
  applyEqValue(trackEl, eqDrag.value, false);
});

document.addEventListener('pointermove', (event) => {
  if (!eqDrag) return;
  event.preventDefault();
  eqDrag.value = eqValueFromPointer(eqDrag.el, event.clientY);
  applyEqValue(eqDrag.el, eqDrag.value, false);
});

document.addEventListener('pointerup', () => {
  if (!eqDrag) return;
  applyEqValue(eqDrag.el, eqDrag.value, true);
  eqDrag = null;
});

document.addEventListener('pointercancel', () => {
  eqDrag = null;
});

document.addEventListener('keydown', (event) => {
  const trackEl = event.target.closest?.('.eq-track');
  if (!trackEl) return;
  const step = event.key === 'ArrowUp' ? 1 : event.key === 'ArrowDown' ? -1 : 0;
  if (!step) return;
  event.preventDefault();
  const current = Number(trackEl.getAttribute('aria-valuenow')) || 0;
  applyEqValue(trackEl, Math.max(-12, Math.min(12, current + step)), true);
});

// Search
const searchInput = $('#search-input');
let searchTimer;
searchInput.addEventListener('input', () => {
  clearTimeout(searchTimer);
  const query = searchInput.value.trim();
  if (query.length === 0) return;
  searchTimer = setTimeout(() => {
    if (query.length >= 2) location.hash = `#/search?q=${encodeURIComponent(query)}`;
  }, 350);
});
searchInput.addEventListener('keydown', (event) => {
  if (event.key === 'Enter') {
    const query = searchInput.value.trim();
    if (!query) return;
    // Close the on-screen keyboard before the results replace the view.
    searchInput.blur();
    rememberSearch(query);
    const target = `#/search?q=${encodeURIComponent(query)}`;
    if (location.hash === target) route();
    else location.hash = target;
  }
});

$('#rescan-btn').addEventListener('click', async () => {
  $('#rescan-btn').classList.add('spin');
  const started = Date.now();
  try {
    await api.rescan();
    setTimeout(async () => {
      $('#rescan-btn').classList.remove('spin');
      await refreshLibrary();
    }, Math.max(2500, Date.now() - started));
  } catch (error) {
    $('#rescan-btn').classList.remove('spin');
    if (!handleAuthError(error)) toast(error.message, 'error');
  }
});

$('#np-pill').addEventListener('click', () => openNowPlaying(state.npTab));

// Player events
player.addEventListener('track', () => {
  updateTrackUi();
  if (state.npOpen) renderNowPlaying();
  updatePlayState();
  updateTimeUi();
});
player.addEventListener('time', () => {
  updateTimeUi();
});
player.addEventListener('buffer', updateBufferUi);
player.addEventListener('state', updatePlayState);
player.addEventListener('mode', updateModeUi);
player.addEventListener('volume', updateVolumeUi);
player.addEventListener('eq', () => {
  if (state.npTab === 'eq' && state.npOpen) renderEqPanel($('#np-panel'));
});
// На телефоне ошибка потока живёт в строке плеера, а не всплывающим тостом:
// тост перекрывал полки. На широком экране остаётся тост.
player.addEventListener('error', (event) => {
  if (window.matchMedia('(max-width: 700px)').matches) {
    const artist = $('#pb-artist');
    if (artist) {
      artist.textContent = 'Поток недоступен';
      artist.title = event.detail;
      artist.classList.add('pb-error');
    }
    return;
  }
  toast(event.detail, 'error');
});

// Broken cover images hide themselves; the wrapper keeps the icon.
document.addEventListener(
  'error',
  (event) => {
    if (event.target instanceof HTMLImageElement) {
      event.target.style.display = 'none';
    }
  },
  true,
);

window.addEventListener('hashchange', route);

// Трек заиграл — «Недавно слушали» на вкладке YouTube Music должна догнать.
let ytmHistoryTimer;
player.addEventListener('track', () => {
  if (!location.hash.startsWith('#/ytm')) return;
  clearTimeout(ytmHistoryTimer);
  ytmHistoryTimer = setTimeout(() => state.ytmPage?.reload({ likes: false }), 1500);
});

// Клик по пункту текущей страницы не меняет hash, поэтому hashchange не
// сработает — перерисовываем вкладку вручную, иначе данные остаются старыми.
document.addEventListener('click', (event) => {
  const link = event.target.closest?.('a[data-nav]');
  if (!link) return;
  const href = link.getAttribute('href');
  const current = location.hash || '#/home';
  if (href === current) {
    event.preventDefault();
    route();
  }
});

// Возврат на вкладку YouTube Music после прослушивания — подтягиваем историю.
document.addEventListener('visibilitychange', () => {
  if (document.visibilityState !== 'visible') return;
  if (location.hash.startsWith('#/ytm')) state.ytmPage?.reload({ likes: false });
});

// Live auto-refill: when the queue ends, ask the session for the next batch.
player.addEventListener('queueend', async () => {
  if (!state.liveMode || !state.liveSessionId) return;
  try {
    // Запасной путь: предзагрузка не успела (ошибка, backoff, долгая пауза).
    const tracks = await api.getLiveSessionNext(state.liveSessionId, 25);
    const fresh = freshTracks(player.queue, tracks);
    if (!fresh.length) {
      toast('Live: новых треков не нашлось', 'warn');
      return;
    }
    player.appendTracks(fresh);
    liveRefill.clearBackoff();
    refreshQueuePanel();
    await player.next(true);
  } catch (error) {
    if (!handleAuthError(error)) toast(error.message, 'error');
  }
});

// Live feedback: play/finish/skip/like/dislike уезжают в сессию волны,
// чтобы сервер учитывал их при сборе следующей порции.
function liveFeedback(track, kind) {
  if (!state.liveMode || !state.liveSessionId || !track) return;
  const positionMs = Math.round((player.audio?.currentTime || 0) * 1000);
  api.sendLiveFeedback(state.liveSessionId, track.id, kind, positionMs).catch(() => {});
}

player.addEventListener('track', (event) => liveFeedback(event.detail, 'play'));
player.addEventListener('finish', (event) => liveFeedback(event.detail, 'finish'));
player.addEventListener('skip', (event) => liveFeedback(event.detail, 'skip'));

// Login / register switch
$('#auth-toggle-register').addEventListener('click', () => showRegister($('#register-invite')?.value || ''));
$('#auth-toggle-login').addEventListener('click', () => {
  if (location.hash.startsWith('#/register')) location.hash = '#/home';
  showLogin();
});
$('#register-invite').addEventListener('change', () => {
  const code = $('#register-invite').value.trim();
  if (code) showRegister(code);
});

const registerChecks = [
  ['register-invite', 0],
  ['register-username', 3],
  ['register-password', 6],
];

function validateRegisterForm() {
  let firstInvalid = null;
  for (const [id, minLength] of registerChecks) {
    const input = $(`#${id}`);
    const error = $(`#${id}-error`);
    const value = input.value.trim();
    let message = '';
    if (!value) message = 'Обязательное поле';
    else if (value.length < minLength) {
      message = `Минимум ${minLength} ${plural(minLength, 'символ', 'символа', 'символов')}`;
    }
    error.textContent = message;
    input.classList.toggle('invalid', Boolean(message));
    if (message) {
      input.setAttribute('aria-invalid', 'true');
      firstInvalid = firstInvalid || input;
    } else {
      input.removeAttribute('aria-invalid');
    }
  }
  if (firstInvalid) firstInvalid.focus();
  return !firstInvalid;
}

$('#register-form').addEventListener('input', (event) => {
  const input = event.target.closest('.input');
  const error = input && $(`#${input.id}-error`);
  if (!error) return;
  error.textContent = '';
  input.classList.remove('invalid');
  input.removeAttribute('aria-invalid');
});

$('#register-form').addEventListener('submit', async (event) => {
  event.preventDefault();
  const button = $('#register-submit');
  const errorBox = $('#register-error');
  errorBox.textContent = '';
  if (!validateRegisterForm()) return;
  button.disabled = true;
  try {
    await api.register({
      invite: $('#register-invite').value.trim(),
      username: $('#register-username').value.trim(),
      password: $('#register-password').value,
      displayName: $('#register-display').value.trim(),
    });
    location.hash = '#/home';
    await bootstrap();
  } catch (error) {
    errorBox.textContent = error.message || 'Не удалось зарегистрироваться';
  } finally {
    button.disabled = false;
  }
});

// Login form
$('#login-form').addEventListener('submit', async (event) => {
  event.preventDefault();
  const button = $('#login-submit');
  const errorBox = $('#login-error');
  errorBox.textContent = '';
  if (button.getAttribute('aria-busy') === 'true') return;
  button.setAttribute('aria-busy', 'true');
  try {
    await api.login($('#login-username').value.trim(), $('#login-password').value);
    await bootstrap();
  } catch (error) {
    errorBox.textContent = error.message || 'Не удалось войти';
  } finally {
    button.removeAttribute('aria-busy');
  }
});

document.addEventListener('keydown', (event) => {
  if (event.key === 'Enter' && !$('#auth-screen').hidden && document.activeElement?.id === 'login-username') {
    $('#login-password')?.focus();
  }
});

window.addEventListener('pagehide', () => {
  if (player.playId) {
    player._finalizePlay(false);
  }
});

// Initial paint
updateVolumeUi();
updateModeUi();
updatePlayState();
updateTimeUi();
bootstrap();
