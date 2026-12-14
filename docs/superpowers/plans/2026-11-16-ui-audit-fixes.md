# UI Audit Fixes Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Устранить три подтверждённых production-дефекта Rustream UI: dead-link настроек, перекрытие «Клавиши» playerbar и доступность неактивных панелей полноэкранного плеера.

**Architecture:** Используются существующие action-delegation, modal и carousel-механизмы. Изменения локальны для `main.js` и `style.css`; новые маршруты, зависимости и тестовая инфраструктура не добавляются.

**Tech Stack:** Vanilla JavaScript ES modules, CSS, Vite 6, Camoufox browser automation.

**Spec:** `docs/superpowers/specs/2026-11-16-ui-audit-fixes-design.md`

## Global Constraints

- Не добавлять новые зависимости, маршруты или backend endpoints.
- Сохранять существующую визуальную систему и механику карусели.
- После правок `rustream-ui/src/` пересобрать UI и убедиться, что `static/` обновился новыми хешами.
- До завершения проверить горячие клавиши Space, N, P, S, M, L, R и затронутые пункты меню.

## Review Focus

- «Настройки» должна открывать modal и на desktop, и на mobile; fallback на Home недопустим.
- «Клавиши» должна оставаться доступной мышью при 1440×900 и всех значениях `--player-h`.
- В полноэкранном плеере неактивные панели не должны попадать в accessibility tree или получать клавиатурный фокус.
- Все вкладки-переключатели остаются доступными с клавиатуры; дополнительная arrow-key навигация не входит в scope.
- Существующие shortcuts `?`, `Escape` и открытие playerbar продолжают работать.

---

### Task 1: Открытие настроек из dropdown

**Files:**
- Modify: `rustream-ui/src/main.js:116-121`

**Interfaces:**
- Consumes: существующий action `open-settings`, обрабатываемый общей delegation-логикой и вызывающий `openSettings()`.
- Produces: dropdown item как `<button data-action="open-settings">` вместо dead-link.

- [ ] **Step 1: Зафиксировать RED**

Проверить production dropdown «Настройки»: клик возвращает на Home, а исходник содержит `href="#/settings"`, но `parseRoute()` не имеет ветки `settings`.

- [ ] **Step 2: Реализовать минимальную правку**

Заменить только `<a ... href="#/settings" role="menuitem">` на `<button ... type="button" data-action="open-settings" role="menuitem">`, сохранив класс, иконку и текст.

- [ ] **Step 3: Проверить GREEN**

Собрать UI, открыть dropdown и подтвердить появление modal «Аккаунт и настройки» на desktop и mobile.

---

### Task 2: Доступность desktop-пункта «Клавиши»

**Files:**
- Modify: `rustream-ui/src/style.css:632-643`

**Interfaces:**
- Consumes: CSS-переменная `--player-h`, используемая `.playerbar`.
- Produces: нижний резерв `.nav`, не зависящий от текущей плотности интерфейса.

- [ ] **Step 1: Зафиксировать RED**

При 1440×900 pointer hit-test кнопки `button.nav-settings` должен завершаться ошибкой перехвата события элементом `#pb-artist` из `footer#playerbar`.

- [ ] **Step 2: Реализовать минимальную правку**

Добавить `.nav` нижний padding через `calc(var(--player-h) + 10px)`, сохранив существующий `padding: 10px 8px` для верхнего и боковых отступов.

- [ ] **Step 3: Проверить GREEN**

Собрать UI и подтвердить pointer hit-test кнопки «Клавиши» без перехвата; проверить compact и large density.

---

### Task 3: ARIA/focus-состояния панелей полноэкранного плеера

**Files:**
- Modify: `rustream-ui/src/main.js:224-238`
- Modify: `rustream-ui/src/main.js:1611-1617`

**Interfaces:**
- Consumes: `state.npTab`, `NP_PAGES`, существующие `.np-tab` и `.np-page`.
- Produces: связанные tab/panel nodes и синхронные `aria-selected`, `aria-hidden`, `inert` states.

- [ ] **Step 1: Зафиксировать RED**

В production при активной вкладке «Текст» ARIA snapshot одновременно содержит «Очередь», «О треке» и «Эквалайзер»; off-screen `.np-page` содержат focusable controls.

- [ ] **Step 2: Добавить статическую tab/panel-связь**

Каждой `.np-tab` задать уникальный `id` и `aria-controls`; каждой `.np-page` — `role="tabpanel"`, `aria-labelledby` и начальное `aria-hidden`/`inert` согласно активной вкладке.

- [ ] **Step 3: Синхронизировать состояния**

Расширить `updateNpTabs()`: для каждой страницы устанавливать `aria-hidden="false"` только активной панели, а для остальных — `aria-hidden="true"` и `inert`. Roving `tabindex` не добавлять, чтобы не требовать новой arrow-key логики.

- [ ] **Step 4: Проверить GREEN**

Собрать UI и проверить ARIA snapshot для всех четырёх вкладок: активная панель доступна, неактивные отсутствуют и не получают focus; переключение вкладок не ломает очередь и эквалайзер.

---

### Task 4: Интеграционная проверка и сборка static

**Files:**
- Modify: generated `static/` output only

- [ ] **Step 1: Выполнить build**

Run: `npm run build` из `rustream-ui/`.
Expected: Vite завершает сборку без ошибок; `static/` содержит новые хеши файлов.

- [ ] **Step 2: Проверить изменённые сценарии**

Проверить dropdown «Настройки», pointer hit-test «Клавиши», четыре вкладки full-player на desktop 1440×900 и mobile 390×844.

- [ ] **Step 3: Проверить горячие клавиши**

Проверить Space, N, P, S, M, L, R, `?` и `Escape` в контексте плеера и full-player.

- [ ] **Step 4: Проверить рабочее дерево**

Убедиться, что изменены только согласованные исходники, план/спецификация и сгенерированный `static/`; `node_modules/` и `target/` не затронуты.
