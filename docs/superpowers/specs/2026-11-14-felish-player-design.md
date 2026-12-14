# DESIGN — перенос Felish-плеера в legacy web UI

**Дата:** 2026-11-14
**Статус:** проект (ожидает reviewer PASS)

## Intent / почему

Удалена UI v2 (`rustream-ui-v2/` + старые статические ассеты). Сервер отдаёт старый legacy UI (`rustream-ui/`). Нужно привести плеер к визуалу макета «Felish/Feishin» (`rustream_v2_ui_ux_feishin_style.tsx` — визуальная спецификация, моковые данные, не подключён к API). Логика воспроизведения (`player.js`) не меняется.

## Goals

- Felish-эстетика плеера: компактный плейл-бар, чип источника (SUBSONIC / YTM / HYBRID), большая обложка в now-playing шите, центрированный транспорт, скользящие страницы вкладок (lyrics/queue/info/eq).
- Сохранить всю существующую функциональность: управление.playback, шарфл/повтор,seek, громкость, эквалайзер, тексты, синхронизация между устройствами.
- Сохранить поддержку 5 тем (violet/ocean/sunset/forest/mono) и тёмного/светлого режима.
- Не ломать wiring: все `id` и `data-action` плеера остаются на тех же элементах.

## Non-goals

- Переписывать роутинг, API, `player.js` логику.
- Добавлять новые npm-пакеты.
- Менять хэш-маршруты (`#/home`, `#/ytm`, `#/live` и т.д.).

## Constraints

- Legacy UI — vanilla JS + Vite, `base: '/static/'`, `outDir: ../static`.
- `player.js` без изменений (или минимальное добавление геттеров).
- Сборка: `cd rustream-ui && npm run build` (vite).
- Старие ассеты v2 удалены — `static/` пересобирается из legacy UI.

## Files changed

### `rustream-ui/src/main.js`
- Пересобрана HTML-структура `.playerbar` (footer): компактнее, слева обложка + мета + чип источника, центр — транспорт, справа — кнопки страниц + громкость.
- Пересобрана HTML-структура `#np` now-playing sheet: большая обложка слева, центрированный транспорт, скользящие страницы.
- Все `id` и `data-action` сохранены: `pb-cover`, `pb-cover-img`, `pb-title`, `pb-artist`, `pb-like`, `pb-dislike`, `shuffle-btn`, `play-btn`, `next`, `prev`, `repeat-btn`, `cur-time`, `total-time`, `seek`, `seek-fill`, `seek-buffer`, `volume`, `volume-btn`, `quality-format`, `quality-detail`, `lyrics-btn`, `eq-btn`, `queue-btn`, `np-backdrop`, `np-sheet`, `np-pages`, `np-page-*`, `np-tabs`, `np-tab`, `np-transport`, `np-seek-*`, `np-volume`, `np-volume-icon`, `np-cur-time`, `np-total-time`, `np-side`, `np-chips`, `now-playing-pill`, `np-pill`.

### `rustream-ui/src/style.css`
- Заменены стили `.playerbar`, `.pb-*`, `.np`, `.np-sheet`, `.np-transport`, `.np-seek-*`, `.np-volume`, `.queue-*` на Felish-подобные: компактность, чипы источников, большая обложка, центрированный транспорт, чёткие рамки, акцент по теме.
- **Новый: Полноэкранный плеер (Felish-style):** обложка 55% слева, 2 строки текста (название + исполнитель/альбом) по центру справа 45%, тёмный полупрозрачный фон, контролы скрыты (автоскрытие). На мобильном (<700px): одна колонка, обложка сверху на всю ширину, текст под ней.
- **Медиа-запросы:** `@media (max-width: 700px)` для fullscreen player, существующие для playerbar/now-playing sheet.
- Новые токены/классы: `.source-chip`, `.np-cover`, `.np-transport` (общая сетка `.playerbar`/`.np-sheet` без дублирующих модификаторов).

### `src/lyrics.rs` (backend)
- Улучшена фильтрация мусорных записей LRCLIB в `is_junk_record`: добавлены паттерны "纯音乐", "请欣赏", "instrumental", "no lyrics", "lyrics not found", "暂无歌词", "歌词不存在", "未找到歌词" и варианты на традиционном китайском. Однострочные теги в квадратных скобках также отбрасываются.

### Untouched
- `rustream-ui/src/player.js` — логика воспроизведения, скрабблинга, синхронизации.
- `rustream-ui/src/api.js`, `icons.js`, `index.html`, `package.json`, `vite.config.js`.
- Роуттинг, темы, модалки, тосты — без изменений.

## Visual decisions (Felish)

- Источник трека: чип `SUBSONIC · FLAC` / `YTM · OPUS` / `КЭШ` — рядом с обложкой плейл-бара и в шите.
- Единый лайк/дизлайк: состояние подсвечивается и в плейл-баре, и в шите.
- Now-playing шит: полноразмерная обложка (min 320px) слева, мета справа, транспорт по центру под обложкой, вкладки снизу со скользящим индикатором.
- **Fullscreen player:** обложка слева 55% (min-height 100vh), справа 45% — две строки (название трека крупно, исполнитель/альбом под ним), тёмный фон `rgba(0,0,0,0.9)`, кнопки управления скрыты до наведения. Мобильная раскладка: одна колонка, обложка `max-width: 320px` по центру, текст под обложкой.
- На мобильном (<768px): шит на всю ширину, обложка берёт больше места, транспорт адаптируется.

## Verification

- `npm run build` проходит без ошибок, `static/` обновился (index.html + assets).
- Camoufox скриншоты ДО и ПОСЛЕ: desktop ~1920x1080, mobile ~390px (плейл-бар + now-playing шит + fullscreen player).
- Reviewer PASS по DESIGN.md + скриншотам.
- Backend: `cargo build --release` + `./deploy/deploy.sh` → LXC 104 (`192.168.10.104:4533`) → `systemctl is-active rustream` → `active`, health checks `/api/health` + Subsonic ping OK.

## Risks

- `static/` на сервере пуст — после сборки нужно пересобрать бинарник и выкатить (`https://music.gameusit.ru`).
- Библиотека пуста на стенде — скриншоты плеера показывают состояние «ничего не играет» (допустимо по задаче).
- LRCLIB может возвращать новые виды мусора — фильтр расширяем по мере обнаружения.