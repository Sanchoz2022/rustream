(function(){const t=document.createElement("link").relList;if(t&&t.supports&&t.supports("modulepreload"))return;for(const n of document.querySelectorAll('link[rel="modulepreload"]'))s(n);new MutationObserver(n=>{for(const i of n)if(i.type==="childList")for(const o of i.addedNodes)o.tagName==="LINK"&&o.rel==="modulepreload"&&s(o)}).observe(document,{childList:!0,subtree:!0});function a(n){const i={};return n.integrity&&(i.integrity=n.integrity),n.referrerPolicy&&(i.referrerPolicy=n.referrerPolicy),n.crossOrigin==="use-credentials"?i.credentials="include":n.crossOrigin==="anonymous"?i.credentials="omit":i.credentials="same-origin",i}function s(n){if(n.ep)return;n.ep=!0;const i=a(n);fetch(n.href,i)}})();const qa={home:"M4 20v-8H2L12 3l10 9h-2v8h-6v-6h-4v6H4z",person:"M12 12a4 4 0 1 0 0-8 4 4 0 0 0 0 8zm0 2c-4.42 0-8 2.24-8 5v1h16v-1c0-2.76-3.58-5-8-5z",album:"M12 2a10 10 0 1 0 0 20 10 10 0 0 0 0-20zm0 14a4 4 0 1 1 0-8 4 4 0 0 1 0 8zm0-6a2 2 0 1 0 0 4 2 2 0 0 0 0-4z",music:"M12 3v10.55A4 4 0 1 0 14 17V7h4V3h-6z",playlist:"M3 6h12v2H3V6zm0 4h12v2H3v-2zm0 4h8v2H3v-2zm12 .5a3.5 3.5 0 1 0 3.5 3.5V9h3V6h-4v8.5a3.5 3.5 0 0 0-2.5-.9z",search:"M15.5 14h-.79l-.28-.27a6.5 6.5 0 1 0-.7.7l.27.28v.79l5 4.99L20.49 19l-4.99-5zm-6 0A4.5 4.5 0 1 1 14 9.5 4.5 4.5 0 0 1 9.5 14z",play:"M8 5v14l11-7L8 5z",pause:"M6 5h4v14H6V5zm8 0h4v14h-4V5z",prev:"M6 6h2v12H6V6zm3.5 6L18 18V6l-8.5 6z",next:"M16 6h2v12h-2V6zM6 18l8.5-6L6 6v12z",shuffle:"M10.59 9.17 5.41 4 4 5.41l5.17 5.17 1.42-1.41zM14.5 4l2.04 2.04L4 18.59 5.41 20 17.96 7.46 20 9.5V4h-5.5zm.33 9.41-1.41 1.41 3.13 3.13L14.5 20H20v-5.5l-2.04 2.04-3.13-3.13z",repeat:"M7 7h10v3l4-4-4-4v3H5v6h2V7zm10 10H7v-3l-4 4 4 4v-3h12v-6h-2v4z",repeatOne:"M7 7h10v3l4-4-4-4v3H5v6h2V7zm10 10H7v-3l-4 4 4 4v-3h12v-6h-2v4zm-4-2V9h-1l-2 1v1h1.5v4H13z",volumeUp:"M3 9v6h4l5 5V4L7 9H3zm13.5 3a4.5 4.5 0 0 0-2.5-4.03v8.05A4.5 4.5 0 0 0 16.5 12zM14 3.23v2.06a6.99 6.99 0 0 1 0 13.42v2.06a9 9 0 0 0 0-17.54z",volumeDown:"M3 9v6h4l5 5V4L7 9H3zm13.5 3a4.5 4.5 0 0 0-2.5-4.03v8.05A4.5 4.5 0 0 0 16.5 12z",volumeOff:"M16.5 12a4.5 4.5 0 0 0-2.5-4.03v2.21l2.45 2.45A4.4 4.4 0 0 0 16.5 12zM19 12a7 7 0 0 1-.94 3.51l1.48 1.48A9 9 0 0 0 14 4.75v2.06A7 7 0 0 1 19 12zM4.27 3 3 4.27 7.73 9H3v6h4l5 5v-6.73l4.25 4.25a7 7 0 0 1-2.25 1.2v2.06a9 9 0 0 0 3.69-1.81L19.73 21 21 19.73l-9-9L4.27 3zM12 4 9.91 6.09 12 8.18V4z",queue:"M15 6H3v2h12V6zm0 4H3v2h12v-2zM3 16h8v-2H3v2zM17 6v8.18a3 3 0 1 0 2 2.82V8h3V6h-5z",lyrics:"M4 4h16v2H4V4zm0 4h10v2H4V8zm0 4h16v2H4v-2zm0 4h10v2H4v-2z",equalizer:"M7 20h2V10H7v10zm4-8h2V4h-2v8zm4 4h2V7h-2v9zM3 20h2v-6H3v6z",close:"M19 6.41 17.59 5 12 10.59 6.41 5 5 6.41 10.59 12 5 17.59 6.41 19 12 13.41 17.59 19 19 17.59 13.41 12 19 6.41z",back:"M20 11H7.83l5.59-5.59L12 4l-8 8 8 8 1.41-1.41L7.83 13H20v-2z",add:"M19 13h-6v6h-2v-6H5v-2h6V5h2v6h6v2z",delete:"M6 19c0 1.1.9 2 2 2h8a2 2 0 0 0 2-2V7H6v12zM8 9h8v10H8V9zm7.5-5-1-1h-5l-1 1H5v2h14V4h-3.5z",heart:"M12 21.35l-1.45-1.32C5.4 15.36 2 12.28 2 8.5 2 5.42 4.42 3 7.5 3c1.74 0 3.41.81 4.5 2.09C13.09 3.81 14.76 3 16.5 3 19.58 3 22 5.42 22 8.5c0 3.78-3.4 6.86-8.55 11.54L12 21.35z",heartOutline:"M16.5 3c-1.74 0-3.41.81-4.5 2.09C10.91 3.81 9.24 3 7.5 3 4.42 3 2 5.42 2 8.5c0 3.78 3.4 6.86 8.55 11.54L12 21.35l1.45-1.32C18.6 15.36 22 12.28 22 8.5 22 5.42 19.58 3 16.5 3zm-4.4 15.55-.1.1-.1-.1C7.14 14.24 4 11.39 4 8.5 4 6.5 5.5 5 7.5 5c1.54 0 3.04.99 3.57 2.36h1.87C13.46 5.99 14.96 5 16.5 5c2 0 3.5 1.5 3.5 3.5 0 2.89-3.14 5.74-7.9 10.05z",more:"M12 8a2 2 0 1 0 0-4 2 2 0 0 0 0 4zm0 2a2 2 0 1 0 0 4 2 2 0 0 0 0-4zm0 6a2 2 0 1 0 0 4 2 2 0 0 0 0-4z",clock:"M12 2a10 10 0 1 0 0 20 10 10 0 0 0 0-20zm0 18a8 8 0 1 1 0-16 8 8 0 0 1 0 16zm.5-13H11v6l5.25 3.15.75-1.23-4.5-2.67V7z",library:"M4 6H2v14a2 2 0 0 0 2 2h14v-2H4V6zm16-4H8a2 2 0 0 0-2 2v12a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V4a2 2 0 0 0-2-2zm-3 9H9V9h8v2zm-2 4H9v-2h6v2zm2-8H9V5h8v2z",refresh:"M17.65 6.35A8 8 0 1 0 19.73 14h-2.08A6 6 0 1 1 12 6c1.66 0 3.14.69 4.22 1.78L13 11h7V4l-2.35 2.35z",edit:"M3 17.25V21h3.75L17.8 9.94l-3.75-3.75L3 17.25zM20.71 7.04a1 1 0 0 0 0-1.41l-2.34-2.34a1 1 0 0 0-1.41 0l-1.83 1.83 3.75 3.75 1.83-1.83z",check:"M9 16.17 4.83 12l-1.42 1.41L9 19 21 7l-1.41-1.41L9 16.17z",wave:"M3 12h2v4H3v-4zm4-4h2v12H7V8zm4-4h2v16h-2V4zm4 6h2v6h-2v-6zm4-2h2v10h-2V8z",radio:"M3.24 6.15C2.51 6.43 2 7.17 2 8v12a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2V8c0-.83-.51-1.57-1.24-1.85L12.7 2.3a1 1 0 0 0-.7 0L3.24 6.15zM8 20a4 4 0 1 1 0-8 4 4 0 0 1 0 8zm10-10H9v2h9v-2zm0 4h-3v2h3v-2z",logout:"M17 7l-1.41 1.41L18.17 11H8v2h10.17l-2.58 2.59L17 17l5-5-5-5zM4 5h8V3H4c-1.1 0-2 .9-2 2v14c0 1.1.9 2 2 2h8v-2H4V5z",thumbDown:"M15 3H6c-.83 0-1.54.5-1.84 1.22l-3.02 7.05c-.09.23-.14.47-.14.73v2c0 1.1.9 2 2 2h6.31l-.95 4.57-.03.32c0 .41.17.79.44 1.06L9.83 23l6.59-6.59c.36-.36.58-.86.58-1.41V5c0-1.1-.9-2-2-2zm4 0v12h4V3h-4z",thumbDownOutline:"M15 3H6c-.83 0-1.54.5-1.84 1.22l-3.02 7.05c-.09.23-.14.47-.14.73v2c0 1.1.9 2 2 2h6.31l-.95 4.57-.03.32c0 .41.17.79.44 1.06L9.83 23l6.59-6.59c.36-.36.58-.86.58-1.41V5c0-1.1-.9-2-2-2zm0 12l-4.34 4.34L12 14H3v-2l3-7h9v10zm4-12h4v12h-4z",thumbUp:"M1 21h4V9H1v12zm22-11c0-1.1-.9-2-2-2h-6.31l.95-4.57.03-.32c0-.41-.17-.79-.44-1.06L14.17 1 7.59 7.59C7.22 7.95 7 8.45 7 9v10c0 1.1.9 2 2 2h9c.83 0 1.54-.5 1.84-1.22l3.02-7.05c.09-.23.14-.47.14-.73v-2z",chart:"M5 9.2h3V19H5V9.2zM10.6 5h2.8v14h-2.8V5zm5.6 8H19v6h-2.8v-6z",palette:"M12 3a9 9 0 0 0 0 18c.83 0 1.5-.67 1.5-1.5 0-.39-.15-.74-.39-1.01-.23-.26-.38-.61-.38-.99 0-.83.67-1.5 1.5-1.5H16a5 5 0 0 0 5-5c0-4.42-4.03-8-9-8zm-5.5 9a1.5 1.5 0 1 1 0-3 1.5 1.5 0 0 1 0 3zm3-4a1.5 1.5 0 1 1 0-3 1.5 1.5 0 0 1 0 3zm5 0a1.5 1.5 0 1 1 0-3 1.5 1.5 0 0 1 0 3zm3 4a1.5 1.5 0 1 1 0-3 1.5 1.5 0 0 1 0 3z",settings:"M19.14 12.94c.04-.3.06-.61.06-.94 0-.32-.02-.64-.07-.94l2.03-1.58a.49.49 0 0 0 .12-.61l-1.92-3.32a.49.49 0 0 0-.59-.22l-2.39.96a7.03 7.03 0 0 0-1.62-.94l-.36-2.54a.48.48 0 0 0-.48-.41h-3.84a.48.48 0 0 0-.47.41l-.36 2.54c-.59.24-1.13.56-1.62.94l-2.39-.96a.49.49 0 0 0-.59.22L2.74 8.87c-.12.21-.08.47.12.61l2.03 1.58c-.05.3-.07.62-.07.94s.02.64.07.94l-2.03 1.58a.49.49 0 0 0-.12.61l1.92 3.32c.12.22.37.29.59.22l2.39-.96c.5.38 1.03.7 1.62.94l.36 2.54c.05.24.24.41.48.41h3.84c.24 0 .44-.17.47-.41l.36-2.54c.59-.24 1.13-.56 1.62-.94l2.39.96c.22.08.47 0 .59-.22l1.92-3.32a.49.49 0 0 0-.12-.61l-2.01-1.58zM12 15.6A3.6 3.6 0 1 1 12 8.4a3.6 3.6 0 0 1 0 7.2z",chevronDown:"M16.59 8.59 12 13.17 7.41 8.59 6 10l6 6 6-6-1.41-1.41z",chevronRight:"M10 6 8.59 7.41 13.17 12l-4.58 4.59L10 18l6-6-6-6z",ytm:"M12 2a10 10 0 1 0 0 20 10 10 0 0 0 0-20zm0 18a8 8 0 1 1 0-16 8 8 0 0 1 0 16zm0-13a5 5 0 1 0 0 10 5 5 0 0 0 0-10zm-1.5 7.25v-4.5L14.5 12l-4 2.25z",copy:"M16 1H4a2 2 0 0 0-2 2v14h2V3h12V1zm3 4H8a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h11a2 2 0 0 0 2-2V7a2 2 0 0 0-2-2zm0 16H8V7h11v14z",link:"M3.9 12a3.1 3.1 0 0 1 3.1-3.1h4V7H7a5 5 0 0 0 0 10h4v-1.9H7A3.1 3.1 0 0 1 3.9 12zM8 13h8v-2H8v2zm9-6h-4v1.9h4a3.1 3.1 0 0 1 0 6.2h-4V17h4a5 5 0 0 0 0-10z",ticket:"M22 10V6a2 2 0 0 0-2-2H4a2 2 0 0 0-2 2v4a2 2 0 0 1 0 4v4a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2v-4a2 2 0 0 1 0-4zm-2-1.46a4 4 0 0 0 0 6.92V18H4v-2.54a4 4 0 0 0 0-6.92V6h16v2.54zM11 15h2v2h-2zm0-4h2v2h-2zm0-4h2v2h-2z",key:"M12.65 10A6 6 0 1 0 12.65 14H17v4h4v-4h2v-4H12.65zM7 14a2 2 0 1 1 0-4 2 2 0 0 1 0 4z",lock:"M18 8h-1V6A5 5 0 0 0 7 6v2H6a2 2 0 0 0-2 2v10a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V10a2 2 0 0 0-2-2zM9 6a3 3 0 0 1 6 0v2H9V6zm9 14H6V10h12v10zm-6-3a2 2 0 1 0 0-4 2 2 0 0 0 0 4z",moreHoriz:"M6 10a2 2 0 1 0 0 4 2 2 0 0 0 0-4zm12 0a2 2 0 1 0 0 4 2 2 0 0 0 0-4zm-6 0a2 2 0 1 0 0 4 2 2 0 0 0 0-4z",queueAdd:"M14 10H3v2h11v-2zm0-4H3v2h11V6zm4 8v-4h-2v4h-4v2h4v4h2v-4h4v-2h-4zM3 16h7v-2H3v2z",sparkle:"M19 9l1.25-2.75L23 5l-2.75-1.25L19 1l-1.25 2.75L15 5l2.75 1.25L19 9zm-7.5.5L9 4 6.5 9.5 1 12l5.5 2.5L9 20l2.5-5.5L17 12l-5.5-2.5zM19 15l-1.25 2.75L15 19l2.75 1.25L19 23l1.25-2.75L23 19l-2.75-1.25L19 15z",external:"M19 19H5V5h7V3H5a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2v-7h-2v7zM14 3v2h3.59l-9.83 9.83 1.41 1.41L19 6.41V10h2V3h-7z",shield:"M12 1 3 5v6c0 5.55 3.84 10.74 9 12 5.16-1.26 9-6.45 9-12V5l-9-4zm0 10.99h7c-.53 4.12-3.28 7.79-7 8.94V12H5V6.3l7-3.11v8.8z",darkMode:"M12 3a9 9 0 1 0 9 9c0-.46-.04-.92-.1-1.36a5.39 5.39 0 0 1-4.4 2.26 5.4 5.4 0 0 1-3.14-9.8A9.3 9.3 0 0 0 12 3z",lightMode:"M12 7a5 5 0 1 0 0 10 5 5 0 0 0 0-10zM2 13h2a1 1 0 0 0 0-2H2a1 1 0 0 0 0 2zm18 0h2a1 1 0 0 0 0-2h-2a1 1 0 0 0 0 2zM11 2v2a1 1 0 0 0 2 0V2a1 1 0 0 0-2 0zm0 18v2a1 1 0 0 0 2 0v-2a1 1 0 0 0-2 0zM5.99 4.58a1 1 0 0 0-1.41 1.41l1.06 1.06a1 1 0 0 0 1.41-1.41L5.99 4.58zm12.37 12.37a1 1 0 0 0-1.41 1.41l1.06 1.06a1 1 0 0 0 1.41-1.41l-1.06-1.06zm1.06-10.96a1 1 0 0 0-1.41-1.41l-1.06 1.06a1 1 0 0 0 1.41 1.41l1.06-1.06zM7.05 18.36a1 1 0 0 0-1.41-1.41l-1.06 1.06a1 1 0 0 0 1.41 1.41l1.06-1.06z",expand:"M7 14H5v5h5v-2H7v-3zm-2-4h2V7h3V5H5v5zm12 7h-3v2h5v-5h-2v3zM14 5v2h3v3h2V5h-5z",sun:"M12 7a5 5 0 1 0 0 10 5 5 0 0 0 0-10zM2 13h2a1 1 0 0 0 0-2H2a1 1 0 0 0 0 2zm18 0h2a1 1 0 0 0 0-2h-2a1 1 0 0 0 0 2zM11 2v2a1 1 0 0 0 2 0V2a1 1 0 0 0-2 0zm0 18v2a1 1 0 0 0 2 0v-2a1 1 0 0 0-2 0zM5.99 4.58a1 1 0 0 0-1.41 1.41l1.06 1.06a1 1 0 0 0 1.41-1.41L5.99 4.58zm12.37 12.37a1 1 0 0 0-1.41 1.41l1.06 1.06a1 1 0 0 0 1.41-1.41l-1.06-1.06zm1.06-10.96a1 1 0 0 0-1.41-1.41l-1.06 1.06a1 1 0 0 0 1.41 1.41l1.06-1.06zM7.05 18.36a1 1 0 0 0-1.41-1.41l-1.06 1.06a1 1 0 0 0 1.41 1.41l1.06-1.06z",moon:"M12 3a9 9 0 1 0 9 9c0-.46-.04-.92-.1-1.36a5.39 5.39 0 0 1-4.4 2.26 5.4 5.4 0 0 1-3.14-9.8A9.3 9.3 0 0 0 12 3z",menu:"M3 6h18v2H3V6zm0 5h18v2H3v-2zm0 5h18v2H3v-2z",eye:"M12 5c-5 0-9 4.5-10 7 1 2.5 5 7 10 7s9-4.5 10-7c-1-2.5-5-7-10-7zm0 12a5 5 0 1 1 0-10 5 5 0 0 1 0 10zm0-3a2 2 0 1 0 0-4 2 2 0 0 0 0 4z",eyeOff:"M12 7c2.76 0 5 2.24 5 5 0 .65-.13 1.26-.36 1.83l2.92 2.92c1.51-1.26 2.7-2.89 3.44-4.75-1.73-4.39-6-7.5-11-7.5-1.4 0-2.74.25-3.98.7l2.16 2.16C10.74 7.13 11.35 7 12 7zM2.71 3.16l1.94 1.94C3.29 6.24 2.06 7.94 1 10c1.73 4.39 6 7.5 11 7.5 1.55 0 3.03-.3 4.38-.84l2.71 2.71 1.27-1.27L3.98 1.89 2.71 3.16zM12 15c-1.03 0-1.96-.42-2.64-1.1l3.54 3.54c-.28.09-.59.14-.9.14z"};function l(e,t=""){const a=qa[e]||qa.music;return`<svg class="icon ${t}" viewBox="0 0 24 24" aria-hidden="true"><path d="${a}"/></svg>`}const Ce="1.16.1",De="rustream-web";class Ut extends Error{constructor(t,a=0,s=""){super(t),this.name="ApiError",this.status=a,this.code=s}}function ds(e){return e===404?"Сервер API не найден. Это статическое превью — запустите rustream, чтобы войти.":e>=501&&e<=504?"Сервер API недоступен. Это статическое превью — запустите rustream, чтобы войти.":`HTTP ${e}`}function fa(e,t={}){const a=new URLSearchParams({v:Ce,c:De,f:"json",...t});return`/rest/${e}.view?${a.toString()}`}async function ct(e,t={}){var i;const a=await fetch(fa(e,t),{credentials:"same-origin"});if(a.status===401)throw new Ut("Требуется вход в аккаунт",401);if(!a.ok)throw new Ut(ds(a.status),a.status);const n=(await a.json())["subsonic-response"];if(!n)throw new Ut("Некорректный ответ сервера");if(n.status!=="ok")throw new Ut(((i=n.error)==null?void 0:i.message)||"Ошибка API");return n}async function M(e,t={}){const a=await fetch(e,{credentials:"same-origin",...t,headers:{"Content-Type":"application/json",...t.headers||{}}});let s=null;try{s=await a.json()}catch{s=null}if(!a.ok){const n=a.status===401?"Требуется вход в аккаунт":ds(a.status);throw new Ut((s==null?void 0:s.error)||n,a.status,(s==null?void 0:s.code)||"")}return s}const $t=(e,t=300)=>e?fa("getCoverArt",{id:e,size:t}):"",Re=e=>fa("stream",{id:e});async function bn(){var a;const e=await ct("getArtists"),t=[];for(const s of((a=e.artists)==null?void 0:a.index)||[])for(const n of s.artist||[])t.push(n);return t}const us=e=>ct("getArtist",{id:e}),ma=e=>ct("getAlbum",{id:e});async function hs(e="alphabeticalByName",t=100,a=0){var n;return((n=(await ct("getAlbumList2",{type:e,size:t,offset:a})).albumList2)==null?void 0:n.album)||[]}async function yn(e=500){var a;return((a=(await ct("getRandomSongs",{size:e})).randomSongs)==null?void 0:a.song)||[]}async function wn(e){return(await ct("search3",{query:e,artistCount:30,albumCount:50,songCount:100})).searchResult3||{artist:[],album:[],song:[]}}async function va(){var t;return((t=(await ct("getPlaylists")).playlists)==null?void 0:t.playlist)||[]}async function $n(e){return(await ct("getPlaylist",{id:e})).playlist}const ps=(e,t=[])=>{const a=new URLSearchParams({v:Ce,c:De,f:"json",name:e});return t.forEach(s=>a.append("songId",s)),fetch(`/rest/createPlaylist.view?${a.toString()}`,{credentials:"same-origin"}).then(s=>s.json()).then(s=>s["subsonic-response"])},Sn=(e,t)=>{const a=new URLSearchParams({v:Ce,c:De,f:"json",playlistId:e,songIdToAdd:t});return fetch(`/rest/updatePlaylist.view?${a.toString()}`,{credentials:"same-origin"}).then(s=>s.json())},kn=(e,t)=>{const a=new URLSearchParams({v:Ce,c:De,f:"json",playlistId:e,songIndexToRemove:String(t)});return fetch(`/rest/updatePlaylist.view?${a.toString()}`,{credentials:"same-origin"}).then(s=>s.json())},En=e=>ct("deletePlaylist",{id:e});async function Tn(){return(await ct("getStarred2")).starred2||{artist:[],album:[],song:[]}}async function Ln(){return M("/api/stats")}async function ue(){return M("/api/me")}async function Mn(){return M("/api/session")}async function sa(){return M("/api/auth/config")}function _n(e,t){return M("/api/auth/login",{method:"POST",body:JSON.stringify({username:e,password:t})})}function fs(){return M("/api/auth/logout",{method:"POST"})}function Ia(e,t){return ms({displayName:e,theme:t})}function ms(e){return M("/api/me",{method:"PATCH",body:JSON.stringify(e)})}async function xn(){return M("/api/me/ratings")}function An(e,t){return M("/api/me/ratings",{method:"PUT",body:JSON.stringify({trackId:e,rating:t})})}function Ye(){return M("/api/admin/lastfm")}function Oa(e,t,a=!1){return M("/api/admin/lastfm",{method:"PUT",body:JSON.stringify({apiKey:e,apiSecret:t,clear:a})})}function Pn(e,t){return M("/api/me/password",{method:"POST",body:JSON.stringify({currentPassword:e,newPassword:t})})}function Ha({lastfmUsername:e,lastfmSessionKey:t,listenbrainzToken:a,scrobbleEnabled:s,scrobbleYtm:n}){return M("/api/me/scrobbling",{method:"PUT",body:JSON.stringify({lastfmUsername:e,lastfmSessionKey:t,listenbrainzToken:a,scrobbleEnabled:s,scrobbleYtm:n})})}function Cn(){return M("/api/me/listenbrainz",{method:"DELETE"})}async function vs(){return M("/api/me/stats")}async function Dn(e,t="web"){return M("/api/plays/start",{method:"POST",body:JSON.stringify({trackId:e,source:t})})}function Na(e,t,a=!1){return M("/api/plays/update",{method:"POST",body:JSON.stringify({playId:e,positionMs:t,completed:a})})}async function zn(e,t=20,a=null){const s={count:t};a!=null&&a.id&&(s.seed={type:a.type||"track",id:a.id});const n=await M("/api/live/session",{method:"POST",body:JSON.stringify(s)});return{sessionId:n.session_id,mode:n.mode,tracks:n.tracks||[]}}async function gs(e,t=20){return(await M(`/api/live/session/${encodeURIComponent(e)}/next?count=${t}`)).tracks||[]}function qn(e,t,a,s=0){return M(`/api/live/session/${encodeURIComponent(e)}/feedback`,{method:"POST",body:JSON.stringify({track_id:t,kind:a,position_ms:s})})}async function In(){return(await M("/api/live/mixes")).mixes||[]}async function On(e,t=!1){return M(`/api/lyrics/${encodeURIComponent(e)}${t?"?refresh=1":""}`)}async function bs(){return M("/api/rescan",{method:"POST"})}async function Hn(){return(await M("/api/users")).users||[]}function Nn({username:e,password:t,displayName:a,isAdmin:s}){return M("/api/users",{method:"POST",body:JSON.stringify({username:e,password:t,displayName:a,isAdmin:s})})}function Rn(){return M("/api/me/history",{method:"DELETE"})}function Yn(e){return M(`/api/users/${e}`,{method:"DELETE"})}function Vn(){return M("/api/lastfm/connect")}function Bn(e=""){return M("/api/lastfm/complete",{method:"POST",body:JSON.stringify({token:e})})}async function jn(){const e=await M("/api/admin/invites");return(e==null?void 0:e.invites)||[]}async function Fn({note:e,expiresInDays:t,maxUses:a,isAdmin:s}){const n=await M("/api/admin/invites",{method:"POST",body:JSON.stringify({note:e,expiresInDays:t,maxUses:a,isAdmin:s})});return n==null?void 0:n.invite}function Un(e){return M(`/api/admin/invites/${encodeURIComponent(e)}`,{method:"DELETE"})}function Xn(e){return M(`/api/auth/invite/${encodeURIComponent(e)}`)}function Wn({invite:e,username:t,password:a,displayName:s}){return M("/api/auth/register",{method:"POST",body:JSON.stringify({invite:e,username:t,password:a,displayName:s||void 0})})}const ys=e=>`${location.origin}/static/index.html#/register?invite=${encodeURIComponent(e)}`;function se(){return M("/api/me/ytm")}function Gn(e){return M("/api/me/ytm",{method:"PUT",body:JSON.stringify({cookies:e})})}function Jn(){return M("/api/me/ytm",{method:"DELETE"})}async function ws(e,t=40){const a=new URLSearchParams({q:e,limit:String(t)}),s=await M(`/api/ytm/search?${a.toString()}`);return(s==null?void 0:s.tracks)||[]}async function $s(e=200){const t=await M(`/api/ytm/liked?limit=${e}`);return(t==null?void 0:t.tracks)||[]}async function Ss(e=40){const t=await M(`/api/ytm/history?limit=${e}`);return(t==null?void 0:t.tracks)||[]}async function Qn(e,t=25){const a=new URLSearchParams({videoId:e,limit:String(t)}),s=await M(`/api/ytm/radio?${a.toString()}`);return(s==null?void 0:s.tracks)||[]}function Kn(){return M("/api/ytm/likes/sync",{method:"POST"})}function Zn(){return M("/api/me/player")}function ti(e){return M("/api/me/player",{method:"PUT",body:JSON.stringify({state:e})})}/**!
 * Sortable 1.15.7
 * @author	RubaXa   <trash@rubaxa.org>
 * @author	owenm    <owen23355@gmail.com>
 * @license MIT
 */function ei(e,t,a){return(t=ii(t))in e?Object.defineProperty(e,t,{value:a,enumerable:!0,configurable:!0,writable:!0}):e[t]=a,e}function ft(){return ft=Object.assign?Object.assign.bind():function(e){for(var t=1;t<arguments.length;t++){var a=arguments[t];for(var s in a)({}).hasOwnProperty.call(a,s)&&(e[s]=a[s])}return e},ft.apply(null,arguments)}function Ra(e,t){var a=Object.keys(e);if(Object.getOwnPropertySymbols){var s=Object.getOwnPropertySymbols(e);t&&(s=s.filter(function(n){return Object.getOwnPropertyDescriptor(e,n).enumerable})),a.push.apply(a,s)}return a}function lt(e){for(var t=1;t<arguments.length;t++){var a=arguments[t]!=null?arguments[t]:{};t%2?Ra(Object(a),!0).forEach(function(s){ei(e,s,a[s])}):Object.getOwnPropertyDescriptors?Object.defineProperties(e,Object.getOwnPropertyDescriptors(a)):Ra(Object(a)).forEach(function(s){Object.defineProperty(e,s,Object.getOwnPropertyDescriptor(a,s))})}return e}function ai(e,t){if(e==null)return{};var a,s,n=si(e,t);if(Object.getOwnPropertySymbols){var i=Object.getOwnPropertySymbols(e);for(s=0;s<i.length;s++)a=i[s],t.indexOf(a)===-1&&{}.propertyIsEnumerable.call(e,a)&&(n[a]=e[a])}return n}function si(e,t){if(e==null)return{};var a={};for(var s in e)if({}.hasOwnProperty.call(e,s)){if(t.indexOf(s)!==-1)continue;a[s]=e[s]}return a}function ni(e,t){if(typeof e!="object"||!e)return e;var a=e[Symbol.toPrimitive];if(a!==void 0){var s=a.call(e,t);if(typeof s!="object")return s;throw new TypeError("@@toPrimitive must return a primitive value.")}return(t==="string"?String:Number)(e)}function ii(e){var t=ni(e,"string");return typeof t=="symbol"?t:t+""}function na(e){"@babel/helpers - typeof";return na=typeof Symbol=="function"&&typeof Symbol.iterator=="symbol"?function(t){return typeof t}:function(t){return t&&typeof Symbol=="function"&&t.constructor===Symbol&&t!==Symbol.prototype?"symbol":typeof t},na(e)}var ri="1.15.7";function ht(e){if(typeof window<"u"&&window.navigator)return!!navigator.userAgent.match(e)}var mt=ht(/(?:Trident.*rv[ :]?11\.|msie|iemobile|Windows Phone)/i),ne=ht(/Edge/i),Ya=ht(/firefox/i),Jt=ht(/safari/i)&&!ht(/chrome/i)&&!ht(/android/i),ga=ht(/iP(ad|od|hone)/i),ks=ht(/chrome/i)&&ht(/android/i),Es={capture:!1,passive:!1};function C(e,t,a){e.addEventListener(t,a,!mt&&Es)}function P(e,t,a){e.removeEventListener(t,a,!mt&&Es)}function we(e,t){if(t){if(t[0]===">"&&(t=t.substring(1)),e)try{if(e.matches)return e.matches(t);if(e.msMatchesSelector)return e.msMatchesSelector(t);if(e.webkitMatchesSelector)return e.webkitMatchesSelector(t)}catch{return!1}return!1}}function Ts(e){return e.host&&e!==document&&e.host.nodeType&&e.host!==e?e.host:e.parentNode}function nt(e,t,a,s){if(e){a=a||document;do{if(t!=null&&(t[0]===">"?e.parentNode===a&&we(e,t):we(e,t))||s&&e===a)return e;if(e===a)break}while(e=Ts(e))}return null}var Va=/\s+/g;function Q(e,t,a){if(e&&t)if(e.classList)e.classList[a?"add":"remove"](t);else{var s=(" "+e.className+" ").replace(Va," ").replace(" "+t+" "," ");e.className=(s+(a?" "+t:"")).replace(Va," ")}}function E(e,t,a){var s=e&&e.style;if(s){if(a===void 0)return document.defaultView&&document.defaultView.getComputedStyle?a=document.defaultView.getComputedStyle(e,""):e.currentStyle&&(a=e.currentStyle),t===void 0?a:a[t];!(t in s)&&t.indexOf("webkit")===-1&&(t="-webkit-"+t),s[t]=a+(typeof a=="string"?"":"px")}}function Ht(e,t){var a="";if(typeof e=="string")a=e;else do{var s=E(e,"transform");s&&s!=="none"&&(a=s+" "+a)}while(!t&&(e=e.parentNode));var n=window.DOMMatrix||window.WebKitCSSMatrix||window.CSSMatrix||window.MSCSSMatrix;return n&&new n(a)}function Ls(e,t,a){if(e){var s=e.getElementsByTagName(t),n=0,i=s.length;if(a)for(;n<i;n++)a(s[n],n);return s}return[]}function rt(){var e=document.scrollingElement;return e||document.documentElement}function R(e,t,a,s,n){if(!(!e.getBoundingClientRect&&e!==window)){var i,o,h,p,d,g,v;if(e!==window&&e.parentNode&&e!==rt()?(i=e.getBoundingClientRect(),o=i.top,h=i.left,p=i.bottom,d=i.right,g=i.height,v=i.width):(o=0,h=0,p=window.innerHeight,d=window.innerWidth,g=window.innerHeight,v=window.innerWidth),(t||a)&&e!==window&&(n=n||e.parentNode,!mt))do if(n&&n.getBoundingClientRect&&(E(n,"transform")!=="none"||a&&E(n,"position")!=="static")){var f=n.getBoundingClientRect();o-=f.top+parseInt(E(n,"border-top-width")),h-=f.left+parseInt(E(n,"border-left-width")),p=o+i.height,d=h+i.width;break}while(n=n.parentNode);if(s&&e!==window){var m=Ht(n||e),$=m&&m.a,x=m&&m.d;m&&(o/=x,h/=$,v/=$,g/=x,p=o+g,d=h+v)}return{top:o,left:h,bottom:p,right:d,width:v,height:g}}}function Ba(e,t,a){for(var s=St(e,!0),n=R(e)[t];s;){var i=R(s)[a],o=void 0;if(o=n>=i,!o)return s;if(s===rt())break;s=St(s,!1)}return!1}function Nt(e,t,a,s){for(var n=0,i=0,o=e.children;i<o.length;){if(o[i].style.display!=="none"&&o[i]!==T.ghost&&(s||o[i]!==T.dragged)&&nt(o[i],a.draggable,e,!1)){if(n===t)return o[i];n++}i++}return null}function ba(e,t){for(var a=e.lastElementChild;a&&(a===T.ghost||E(a,"display")==="none"||t&&!we(a,t));)a=a.previousElementSibling;return a||null}function tt(e,t){var a=0;if(!e||!e.parentNode)return-1;for(;e=e.previousElementSibling;)e.nodeName.toUpperCase()!=="TEMPLATE"&&e!==T.clone&&(!t||we(e,t))&&a++;return a}function ja(e){var t=0,a=0,s=rt();if(e)do{var n=Ht(e),i=n.a,o=n.d;t+=e.scrollLeft*i,a+=e.scrollTop*o}while(e!==s&&(e=e.parentNode));return[t,a]}function oi(e,t){for(var a in e)if(e.hasOwnProperty(a)){for(var s in t)if(t.hasOwnProperty(s)&&t[s]===e[a][s])return Number(a)}return-1}function St(e,t){if(!e||!e.getBoundingClientRect)return rt();var a=e,s=!1;do if(a.clientWidth<a.scrollWidth||a.clientHeight<a.scrollHeight){var n=E(a);if(a.clientWidth<a.scrollWidth&&(n.overflowX=="auto"||n.overflowX=="scroll")||a.clientHeight<a.scrollHeight&&(n.overflowY=="auto"||n.overflowY=="scroll")){if(!a.getBoundingClientRect||a===document.body)return rt();if(s||t)return a;s=!0}}while(a=a.parentNode);return rt()}function li(e,t){if(e&&t)for(var a in t)t.hasOwnProperty(a)&&(e[a]=t[a]);return e}function Ve(e,t){return Math.round(e.top)===Math.round(t.top)&&Math.round(e.left)===Math.round(t.left)&&Math.round(e.height)===Math.round(t.height)&&Math.round(e.width)===Math.round(t.width)}var Qt;function Ms(e,t){return function(){if(!Qt){var a=arguments,s=this;a.length===1?e.call(s,a[0]):e.apply(s,a),Qt=setTimeout(function(){Qt=void 0},t)}}}function ci(){clearTimeout(Qt),Qt=void 0}function _s(e,t,a){e.scrollLeft+=t,e.scrollTop+=a}function xs(e){var t=window.Polymer,a=window.jQuery||window.Zepto;return t&&t.dom?t.dom(e).cloneNode(!0):a?a(e).clone(!0)[0]:e.cloneNode(!0)}function As(e,t,a){var s={};return Array.from(e.children).forEach(function(n){var i,o,h,p;if(!(!nt(n,t.draggable,e,!1)||n.animated||n===a)){var d=R(n);s.left=Math.min((i=s.left)!==null&&i!==void 0?i:1/0,d.left),s.top=Math.min((o=s.top)!==null&&o!==void 0?o:1/0,d.top),s.right=Math.max((h=s.right)!==null&&h!==void 0?h:-1/0,d.right),s.bottom=Math.max((p=s.bottom)!==null&&p!==void 0?p:-1/0,d.bottom)}}),s.width=s.right-s.left,s.height=s.bottom-s.top,s.x=s.left,s.y=s.top,s}var W="Sortable"+new Date().getTime();function di(){var e=[],t;return{captureAnimationState:function(){if(e=[],!!this.options.animation){var s=[].slice.call(this.el.children);s.forEach(function(n){if(!(E(n,"display")==="none"||n===T.ghost)){e.push({target:n,rect:R(n)});var i=lt({},e[e.length-1].rect);if(n.thisAnimationDuration){var o=Ht(n,!0);o&&(i.top-=o.f,i.left-=o.e)}n.fromRect=i}})}},addAnimationState:function(s){e.push(s)},removeAnimationState:function(s){e.splice(oi(e,{target:s}),1)},animateAll:function(s){var n=this;if(!this.options.animation){clearTimeout(t),typeof s=="function"&&s();return}var i=!1,o=0;e.forEach(function(h){var p=0,d=h.target,g=d.fromRect,v=R(d),f=d.prevFromRect,m=d.prevToRect,$=h.rect,x=Ht(d,!0);x&&(v.top-=x.f,v.left-=x.e),d.toRect=v,d.thisAnimationDuration&&Ve(f,v)&&!Ve(g,v)&&($.top-v.top)/($.left-v.left)===(g.top-v.top)/(g.left-v.left)&&(p=hi($,f,m,n.options)),Ve(v,g)||(d.prevFromRect=g,d.prevToRect=v,p||(p=n.options.animation),n.animate(d,$,v,p)),p&&(i=!0,o=Math.max(o,p),clearTimeout(d.animationResetTimer),d.animationResetTimer=setTimeout(function(){d.animationTime=0,d.prevFromRect=null,d.fromRect=null,d.prevToRect=null,d.thisAnimationDuration=null},p),d.thisAnimationDuration=p)}),clearTimeout(t),i?t=setTimeout(function(){typeof s=="function"&&s()},o):typeof s=="function"&&s(),e=[]},animate:function(s,n,i,o){if(o){E(s,"transition",""),E(s,"transform","");var h=Ht(this.el),p=h&&h.a,d=h&&h.d,g=(n.left-i.left)/(p||1),v=(n.top-i.top)/(d||1);s.animatingX=!!g,s.animatingY=!!v,E(s,"transform","translate3d("+g+"px,"+v+"px,0)"),this.forRepaintDummy=ui(s),E(s,"transition","transform "+o+"ms"+(this.options.easing?" "+this.options.easing:"")),E(s,"transform","translate3d(0,0,0)"),typeof s.animated=="number"&&clearTimeout(s.animated),s.animated=setTimeout(function(){E(s,"transition",""),E(s,"transform",""),s.animated=!1,s.animatingX=!1,s.animatingY=!1},o)}}}}function ui(e){return e.offsetWidth}function hi(e,t,a,s){return Math.sqrt(Math.pow(t.top-e.top,2)+Math.pow(t.left-e.left,2))/Math.sqrt(Math.pow(t.top-a.top,2)+Math.pow(t.left-a.left,2))*s.animation}var Pt=[],Be={initializeByDefault:!0},ie={mount:function(t){for(var a in Be)Be.hasOwnProperty(a)&&!(a in t)&&(t[a]=Be[a]);Pt.forEach(function(s){if(s.pluginName===t.pluginName)throw"Sortable: Cannot mount plugin ".concat(t.pluginName," more than once")}),Pt.push(t)},pluginEvent:function(t,a,s){var n=this;this.eventCanceled=!1,s.cancel=function(){n.eventCanceled=!0};var i=t+"Global";Pt.forEach(function(o){a[o.pluginName]&&(a[o.pluginName][i]&&a[o.pluginName][i](lt({sortable:a},s)),a.options[o.pluginName]&&a[o.pluginName][t]&&a[o.pluginName][t](lt({sortable:a},s)))})},initializePlugins:function(t,a,s,n){Pt.forEach(function(h){var p=h.pluginName;if(!(!t.options[p]&&!h.initializeByDefault)){var d=new h(t,a,t.options);d.sortable=t,d.options=t.options,t[p]=d,ft(s,d.defaults)}});for(var i in t.options)if(t.options.hasOwnProperty(i)){var o=this.modifyOption(t,i,t.options[i]);typeof o<"u"&&(t.options[i]=o)}},getEventProperties:function(t,a){var s={};return Pt.forEach(function(n){typeof n.eventProperties=="function"&&ft(s,n.eventProperties.call(a[n.pluginName],t))}),s},modifyOption:function(t,a,s){var n;return Pt.forEach(function(i){t[i.pluginName]&&i.optionListeners&&typeof i.optionListeners[a]=="function"&&(n=i.optionListeners[a].call(t[i.pluginName],s))}),n}};function pi(e){var t=e.sortable,a=e.rootEl,s=e.name,n=e.targetEl,i=e.cloneEl,o=e.toEl,h=e.fromEl,p=e.oldIndex,d=e.newIndex,g=e.oldDraggableIndex,v=e.newDraggableIndex,f=e.originalEvent,m=e.putSortable,$=e.extraEventProperties;if(t=t||a&&a[W],!!t){var x,_=t.options,A="on"+s.charAt(0).toUpperCase()+s.substr(1);window.CustomEvent&&!mt&&!ne?x=new CustomEvent(s,{bubbles:!0,cancelable:!0}):(x=document.createEvent("Event"),x.initEvent(s,!0,!0)),x.to=o||a,x.from=h||a,x.item=n||a,x.clone=i,x.oldIndex=p,x.newIndex=d,x.oldDraggableIndex=g,x.newDraggableIndex=v,x.originalEvent=f,x.pullMode=m?m.lastPutMode:void 0;var k=lt(lt({},$),ie.getEventProperties(s,t));for(var D in k)x[D]=k[D];a&&a.dispatchEvent(x),_[A]&&_[A].call(t,x)}}var fi=["evt"],X=function(t,a){var s=arguments.length>2&&arguments[2]!==void 0?arguments[2]:{},n=s.evt,i=ai(s,fi);ie.pluginEvent.bind(T)(t,a,lt({dragEl:y,parentEl:H,ghostEl:L,rootEl:I,nextEl:_t,lastDownEl:ve,cloneEl:O,cloneHidden:wt,dragStarted:Xt,putSortable:V,activeSortable:T.active,originalEvent:n,oldIndex:It,oldDraggableIndex:Kt,newIndex:K,newDraggableIndex:yt,hideGhostForTarget:zs,unhideGhostForTarget:qs,cloneNowHidden:function(){wt=!0},cloneNowShown:function(){wt=!1},dispatchSortableEvent:function(h){j({sortable:a,name:h,originalEvent:n})}},i))};function j(e){pi(lt({putSortable:V,cloneEl:O,targetEl:y,rootEl:I,oldIndex:It,oldDraggableIndex:Kt,newIndex:K,newDraggableIndex:yt},e))}var y,H,L,I,_t,ve,O,wt,It,K,Kt,yt,he,V,zt=!1,$e=!1,Se=[],Lt,st,je,Fe,Fa,Ua,Xt,Ct,Zt,te=!1,pe=!1,ge,B,Ue=[],ia=!1,ke=[],ze=typeof document<"u",fe=ga,Xa=ne||mt?"cssFloat":"float",mi=ze&&!ks&&!ga&&"draggable"in document.createElement("div"),Ps=(function(){if(ze){if(mt)return!1;var e=document.createElement("x");return e.style.cssText="pointer-events:auto",e.style.pointerEvents==="auto"}})(),Cs=function(t,a){var s=E(t),n=parseInt(s.width)-parseInt(s.paddingLeft)-parseInt(s.paddingRight)-parseInt(s.borderLeftWidth)-parseInt(s.borderRightWidth),i=Nt(t,0,a),o=Nt(t,1,a),h=i&&E(i),p=o&&E(o),d=h&&parseInt(h.marginLeft)+parseInt(h.marginRight)+R(i).width,g=p&&parseInt(p.marginLeft)+parseInt(p.marginRight)+R(o).width;if(s.display==="flex")return s.flexDirection==="column"||s.flexDirection==="column-reverse"?"vertical":"horizontal";if(s.display==="grid")return s.gridTemplateColumns.split(" ").length<=1?"vertical":"horizontal";if(i&&h.float&&h.float!=="none"){var v=h.float==="left"?"left":"right";return o&&(p.clear==="both"||p.clear===v)?"vertical":"horizontal"}return i&&(h.display==="block"||h.display==="flex"||h.display==="table"||h.display==="grid"||d>=n&&s[Xa]==="none"||o&&s[Xa]==="none"&&d+g>n)?"vertical":"horizontal"},vi=function(t,a,s){var n=s?t.left:t.top,i=s?t.right:t.bottom,o=s?t.width:t.height,h=s?a.left:a.top,p=s?a.right:a.bottom,d=s?a.width:a.height;return n===h||i===p||n+o/2===h+d/2},gi=function(t,a){var s;return Se.some(function(n){var i=n[W].options.emptyInsertThreshold;if(!(!i||ba(n))){var o=R(n),h=t>=o.left-i&&t<=o.right+i,p=a>=o.top-i&&a<=o.bottom+i;if(h&&p)return s=n}}),s},Ds=function(t){function a(i,o){return function(h,p,d,g){var v=h.options.group.name&&p.options.group.name&&h.options.group.name===p.options.group.name;if(i==null&&(o||v))return!0;if(i==null||i===!1)return!1;if(o&&i==="clone")return i;if(typeof i=="function")return a(i(h,p,d,g),o)(h,p,d,g);var f=(o?h:p).options.group.name;return i===!0||typeof i=="string"&&i===f||i.join&&i.indexOf(f)>-1}}var s={},n=t.group;(!n||na(n)!="object")&&(n={name:n}),s.name=n.name,s.checkPull=a(n.pull,!0),s.checkPut=a(n.put),s.revertClone=n.revertClone,t.group=s},zs=function(){!Ps&&L&&E(L,"display","none")},qs=function(){!Ps&&L&&E(L,"display","")};ze&&!ks&&document.addEventListener("click",function(e){if($e)return e.preventDefault(),e.stopPropagation&&e.stopPropagation(),e.stopImmediatePropagation&&e.stopImmediatePropagation(),$e=!1,!1},!0);var Mt=function(t){if(y){t=t.touches?t.touches[0]:t;var a=gi(t.clientX,t.clientY);if(a){var s={};for(var n in t)t.hasOwnProperty(n)&&(s[n]=t[n]);s.target=s.rootEl=a,s.preventDefault=void 0,s.stopPropagation=void 0,a[W]._onDragOver(s)}}},bi=function(t){y&&y.parentNode[W]._isOutsideThisEl(t.target)};function T(e,t){if(!(e&&e.nodeType&&e.nodeType===1))throw"Sortable: `el` must be an HTMLElement, not ".concat({}.toString.call(e));this.el=e,this.options=t=ft({},t),e[W]=this;var a={group:null,sort:!0,disabled:!1,store:null,handle:null,draggable:/^[uo]l$/i.test(e.nodeName)?">li":">*",swapThreshold:1,invertSwap:!1,invertedSwapThreshold:null,removeCloneOnHide:!0,direction:function(){return Cs(e,this.options)},ghostClass:"sortable-ghost",chosenClass:"sortable-chosen",dragClass:"sortable-drag",ignore:"a, img",filter:null,preventOnFilter:!0,animation:0,easing:null,setData:function(o,h){o.setData("Text",h.textContent)},dropBubble:!1,dragoverBubble:!1,dataIdAttr:"data-id",delay:0,delayOnTouchOnly:!1,touchStartThreshold:(Number.parseInt?Number:window).parseInt(window.devicePixelRatio,10)||1,forceFallback:!1,fallbackClass:"sortable-fallback",fallbackOnBody:!1,fallbackTolerance:0,fallbackOffset:{x:0,y:0},supportPointer:T.supportPointer!==!1&&"PointerEvent"in window&&(!Jt||ga),emptyInsertThreshold:5};ie.initializePlugins(this,e,a);for(var s in a)!(s in t)&&(t[s]=a[s]);Ds(t);for(var n in this)n.charAt(0)==="_"&&typeof this[n]=="function"&&(this[n]=this[n].bind(this));this.nativeDraggable=t.forceFallback?!1:mi,this.nativeDraggable&&(this.options.touchStartThreshold=1),t.supportPointer?C(e,"pointerdown",this._onTapStart):(C(e,"mousedown",this._onTapStart),C(e,"touchstart",this._onTapStart)),this.nativeDraggable&&(C(e,"dragover",this),C(e,"dragenter",this)),Se.push(this.el),t.store&&t.store.get&&this.sort(t.store.get(this)||[]),ft(this,di())}T.prototype={constructor:T,_isOutsideThisEl:function(t){!this.el.contains(t)&&t!==this.el&&(Ct=null)},_getDirection:function(t,a){return typeof this.options.direction=="function"?this.options.direction.call(this,t,a,y):this.options.direction},_onTapStart:function(t){if(t.cancelable){var a=this,s=this.el,n=this.options,i=n.preventOnFilter,o=t.type,h=t.touches&&t.touches[0]||t.pointerType&&t.pointerType==="touch"&&t,p=(h||t).target,d=t.target.shadowRoot&&(t.path&&t.path[0]||t.composedPath&&t.composedPath()[0])||p,g=n.filter;if(Li(s),!y&&!(/mousedown|pointerdown/.test(o)&&t.button!==0||n.disabled)&&!d.isContentEditable&&!(!this.nativeDraggable&&Jt&&p&&p.tagName.toUpperCase()==="SELECT")&&(p=nt(p,n.draggable,s,!1),!(p&&p.animated)&&ve!==p)){if(It=tt(p),Kt=tt(p,n.draggable),typeof g=="function"){if(g.call(this,t,p,this)){j({sortable:a,rootEl:d,name:"filter",targetEl:p,toEl:s,fromEl:s}),X("filter",a,{evt:t}),i&&t.preventDefault();return}}else if(g&&(g=g.split(",").some(function(v){if(v=nt(d,v.trim(),s,!1),v)return j({sortable:a,rootEl:v,name:"filter",targetEl:p,fromEl:s,toEl:s}),X("filter",a,{evt:t}),!0}),g)){i&&t.preventDefault();return}n.handle&&!nt(d,n.handle,s,!1)||this._prepareDragStart(t,h,p)}}},_prepareDragStart:function(t,a,s){var n=this,i=n.el,o=n.options,h=i.ownerDocument,p;if(s&&!y&&s.parentNode===i){var d=R(s);if(I=i,y=s,H=y.parentNode,_t=y.nextSibling,ve=s,he=o.group,T.dragged=y,Lt={target:y,clientX:(a||t).clientX,clientY:(a||t).clientY},Fa=Lt.clientX-d.left,Ua=Lt.clientY-d.top,this._lastX=(a||t).clientX,this._lastY=(a||t).clientY,y.style["will-change"]="all",p=function(){if(X("delayEnded",n,{evt:t}),T.eventCanceled){n._onDrop();return}n._disableDelayedDragEvents(),!Ya&&n.nativeDraggable&&(y.draggable=!0),n._triggerDragStart(t,a),j({sortable:n,name:"choose",originalEvent:t}),Q(y,o.chosenClass,!0)},o.ignore.split(",").forEach(function(g){Ls(y,g.trim(),Xe)}),C(h,"dragover",Mt),C(h,"mousemove",Mt),C(h,"touchmove",Mt),o.supportPointer?(C(h,"pointerup",n._onDrop),!this.nativeDraggable&&C(h,"pointercancel",n._onDrop)):(C(h,"mouseup",n._onDrop),C(h,"touchend",n._onDrop),C(h,"touchcancel",n._onDrop)),Ya&&this.nativeDraggable&&(this.options.touchStartThreshold=4,y.draggable=!0),X("delayStart",this,{evt:t}),o.delay&&(!o.delayOnTouchOnly||a)&&(!this.nativeDraggable||!(ne||mt))){if(T.eventCanceled){this._onDrop();return}o.supportPointer?(C(h,"pointerup",n._disableDelayedDrag),C(h,"pointercancel",n._disableDelayedDrag)):(C(h,"mouseup",n._disableDelayedDrag),C(h,"touchend",n._disableDelayedDrag),C(h,"touchcancel",n._disableDelayedDrag)),C(h,"mousemove",n._delayedDragTouchMoveHandler),C(h,"touchmove",n._delayedDragTouchMoveHandler),o.supportPointer&&C(h,"pointermove",n._delayedDragTouchMoveHandler),n._dragStartTimer=setTimeout(p,o.delay)}else p()}},_delayedDragTouchMoveHandler:function(t){var a=t.touches?t.touches[0]:t;Math.max(Math.abs(a.clientX-this._lastX),Math.abs(a.clientY-this._lastY))>=Math.floor(this.options.touchStartThreshold/(this.nativeDraggable&&window.devicePixelRatio||1))&&this._disableDelayedDrag()},_disableDelayedDrag:function(){y&&Xe(y),clearTimeout(this._dragStartTimer),this._disableDelayedDragEvents()},_disableDelayedDragEvents:function(){var t=this.el.ownerDocument;P(t,"mouseup",this._disableDelayedDrag),P(t,"touchend",this._disableDelayedDrag),P(t,"touchcancel",this._disableDelayedDrag),P(t,"pointerup",this._disableDelayedDrag),P(t,"pointercancel",this._disableDelayedDrag),P(t,"mousemove",this._delayedDragTouchMoveHandler),P(t,"touchmove",this._delayedDragTouchMoveHandler),P(t,"pointermove",this._delayedDragTouchMoveHandler)},_triggerDragStart:function(t,a){a=a||t.pointerType=="touch"&&t,!this.nativeDraggable||a?this.options.supportPointer?C(document,"pointermove",this._onTouchMove):a?C(document,"touchmove",this._onTouchMove):C(document,"mousemove",this._onTouchMove):(C(y,"dragend",this),C(I,"dragstart",this._onDragStart));try{document.selection?be(function(){document.selection.empty()}):window.getSelection().removeAllRanges()}catch{}},_dragStarted:function(t,a){if(zt=!1,I&&y){X("dragStarted",this,{evt:a}),this.nativeDraggable&&C(document,"dragover",bi);var s=this.options;!t&&Q(y,s.dragClass,!1),Q(y,s.ghostClass,!0),T.active=this,t&&this._appendGhost(),j({sortable:this,name:"start",originalEvent:a})}else this._nulling()},_emulateDragOver:function(){if(st){this._lastX=st.clientX,this._lastY=st.clientY,zs();for(var t=document.elementFromPoint(st.clientX,st.clientY),a=t;t&&t.shadowRoot&&(t=t.shadowRoot.elementFromPoint(st.clientX,st.clientY),t!==a);)a=t;if(y.parentNode[W]._isOutsideThisEl(t),a)do{if(a[W]){var s=void 0;if(s=a[W]._onDragOver({clientX:st.clientX,clientY:st.clientY,target:t,rootEl:a}),s&&!this.options.dragoverBubble)break}t=a}while(a=Ts(a));qs()}},_onTouchMove:function(t){if(Lt){var a=this.options,s=a.fallbackTolerance,n=a.fallbackOffset,i=t.touches?t.touches[0]:t,o=L&&Ht(L,!0),h=L&&o&&o.a,p=L&&o&&o.d,d=fe&&B&&ja(B),g=(i.clientX-Lt.clientX+n.x)/(h||1)+(d?d[0]-Ue[0]:0)/(h||1),v=(i.clientY-Lt.clientY+n.y)/(p||1)+(d?d[1]-Ue[1]:0)/(p||1);if(!T.active&&!zt){if(s&&Math.max(Math.abs(i.clientX-this._lastX),Math.abs(i.clientY-this._lastY))<s)return;this._onDragStart(t,!0)}if(L){o?(o.e+=g-(je||0),o.f+=v-(Fe||0)):o={a:1,b:0,c:0,d:1,e:g,f:v};var f="matrix(".concat(o.a,",").concat(o.b,",").concat(o.c,",").concat(o.d,",").concat(o.e,",").concat(o.f,")");E(L,"webkitTransform",f),E(L,"mozTransform",f),E(L,"msTransform",f),E(L,"transform",f),je=g,Fe=v,st=i}t.cancelable&&t.preventDefault()}},_appendGhost:function(){if(!L){var t=this.options.fallbackOnBody?document.body:I,a=R(y,!0,fe,!0,t),s=this.options;if(fe){for(B=t;E(B,"position")==="static"&&E(B,"transform")==="none"&&B!==document;)B=B.parentNode;B!==document.body&&B!==document.documentElement?(B===document&&(B=rt()),a.top+=B.scrollTop,a.left+=B.scrollLeft):B=rt(),Ue=ja(B)}L=y.cloneNode(!0),Q(L,s.ghostClass,!1),Q(L,s.fallbackClass,!0),Q(L,s.dragClass,!0),E(L,"transition",""),E(L,"transform",""),E(L,"box-sizing","border-box"),E(L,"margin",0),E(L,"top",a.top),E(L,"left",a.left),E(L,"width",a.width),E(L,"height",a.height),E(L,"opacity","0.8"),E(L,"position",fe?"absolute":"fixed"),E(L,"zIndex","100000"),E(L,"pointerEvents","none"),T.ghost=L,t.appendChild(L),E(L,"transform-origin",Fa/parseInt(L.style.width)*100+"% "+Ua/parseInt(L.style.height)*100+"%")}},_onDragStart:function(t,a){var s=this,n=t.dataTransfer,i=s.options;if(X("dragStart",this,{evt:t}),T.eventCanceled){this._onDrop();return}X("setupClone",this),T.eventCanceled||(O=xs(y),O.removeAttribute("id"),O.draggable=!1,O.style["will-change"]="",this._hideClone(),Q(O,this.options.chosenClass,!1),T.clone=O),s.cloneId=be(function(){X("clone",s),!T.eventCanceled&&(s.options.removeCloneOnHide||I.insertBefore(O,y),s._hideClone(),j({sortable:s,name:"clone"}))}),!a&&Q(y,i.dragClass,!0),a?($e=!0,s._loopId=setInterval(s._emulateDragOver,50)):(P(document,"mouseup",s._onDrop),P(document,"touchend",s._onDrop),P(document,"touchcancel",s._onDrop),n&&(n.effectAllowed="move",i.setData&&i.setData.call(s,n,y)),C(document,"drop",s),E(y,"transform","translateZ(0)")),zt=!0,s._dragStartId=be(s._dragStarted.bind(s,a,t)),C(document,"selectstart",s),Xt=!0,window.getSelection().removeAllRanges(),Jt&&E(document.body,"user-select","none")},_onDragOver:function(t){var a=this.el,s=t.target,n,i,o,h=this.options,p=h.group,d=T.active,g=he===p,v=h.sort,f=V||d,m,$=this,x=!1;if(ia)return;function _(Ft,vn){X(Ft,$,lt({evt:t,isOwner:g,axis:m?"vertical":"horizontal",revert:o,dragRect:n,targetRect:i,canSort:v,fromSortable:f,target:s,completed:k,onMove:function(za,gn){return me(I,a,y,n,za,R(za),t,gn)},changed:D},vn))}function A(){_("dragOverAnimationCapture"),$.captureAnimationState(),$!==f&&f.captureAnimationState()}function k(Ft){return _("dragOverCompleted",{insertion:Ft}),Ft&&(g?d._hideClone():d._showClone($),$!==f&&(Q(y,V?V.options.ghostClass:d.options.ghostClass,!1),Q(y,h.ghostClass,!0)),V!==$&&$!==T.active?V=$:$===T.active&&V&&(V=null),f===$&&($._ignoreWhileAnimating=s),$.animateAll(function(){_("dragOverAnimationComplete"),$._ignoreWhileAnimating=null}),$!==f&&(f.animateAll(),f._ignoreWhileAnimating=null)),(s===y&&!y.animated||s===a&&!s.animated)&&(Ct=null),!h.dragoverBubble&&!t.rootEl&&s!==document&&(y.parentNode[W]._isOutsideThisEl(t.target),!Ft&&Mt(t)),!h.dragoverBubble&&t.stopPropagation&&t.stopPropagation(),x=!0}function D(){K=tt(y),yt=tt(y,h.draggable),j({sortable:$,name:"change",toEl:a,newIndex:K,newDraggableIndex:yt,originalEvent:t})}if(t.preventDefault!==void 0&&t.cancelable&&t.preventDefault(),s=nt(s,h.draggable,a,!0),_("dragOver"),T.eventCanceled)return x;if(y.contains(t.target)||s.animated&&s.animatingX&&s.animatingY||$._ignoreWhileAnimating===s)return k(!1);if($e=!1,d&&!h.disabled&&(g?v||(o=H!==I):V===this||(this.lastPutMode=he.checkPull(this,d,y,t))&&p.checkPut(this,d,y,t))){if(m=this._getDirection(t,s)==="vertical",n=R(y),_("dragOverValid"),T.eventCanceled)return x;if(o)return H=I,A(),this._hideClone(),_("revert"),T.eventCanceled||(_t?I.insertBefore(y,_t):I.appendChild(y)),k(!0);var z=ba(a,h.draggable);if(!z||Si(t,m,this)&&!z.animated){if(z===y)return k(!1);if(z&&a===t.target&&(s=z),s&&(i=R(s)),me(I,a,y,n,s,i,t,!!s)!==!1)return A(),z&&z.nextSibling?a.insertBefore(y,z.nextSibling):a.appendChild(y),H=a,D(),k(!0)}else if(z&&$i(t,m,this)){var G=Nt(a,0,h,!0);if(G===y)return k(!1);if(s=G,i=R(s),me(I,a,y,n,s,i,t,!1)!==!1)return A(),a.insertBefore(y,G),H=a,D(),k(!0)}else if(s.parentNode===a){i=R(s);var U=0,Et,Yt=y.parentNode!==a,J=!vi(y.animated&&y.toRect||n,s.animated&&s.toRect||i,m),Vt=m?"top":"left",gt=Ba(s,"top","top")||Ba(y,"top","top"),Bt=gt?gt.scrollTop:void 0;Ct!==s&&(Et=i[Vt],te=!1,pe=!J&&h.invertSwap||Yt),U=ki(t,s,i,m,J?1:h.swapThreshold,h.invertedSwapThreshold==null?h.swapThreshold:h.invertedSwapThreshold,pe,Ct===s);var dt;if(U!==0){var Tt=tt(y);do Tt-=U,dt=H.children[Tt];while(dt&&(E(dt,"display")==="none"||dt===L))}if(U===0||dt===s)return k(!1);Ct=s,Zt=U;var jt=s.nextElementSibling,bt=!1;bt=U===1;var de=me(I,a,y,n,s,i,t,bt);if(de!==!1)return(de===1||de===-1)&&(bt=de===1),ia=!0,setTimeout(wi,30),A(),bt&&!jt?a.appendChild(y):s.parentNode.insertBefore(y,bt?jt:s),gt&&_s(gt,0,Bt-gt.scrollTop),H=y.parentNode,Et!==void 0&&!pe&&(ge=Math.abs(Et-R(s)[Vt])),D(),k(!0)}if(a.contains(y))return k(!1)}return!1},_ignoreWhileAnimating:null,_offMoveEvents:function(){P(document,"mousemove",this._onTouchMove),P(document,"touchmove",this._onTouchMove),P(document,"pointermove",this._onTouchMove),P(document,"dragover",Mt),P(document,"mousemove",Mt),P(document,"touchmove",Mt)},_offUpEvents:function(){var t=this.el.ownerDocument;P(t,"mouseup",this._onDrop),P(t,"touchend",this._onDrop),P(t,"pointerup",this._onDrop),P(t,"pointercancel",this._onDrop),P(t,"touchcancel",this._onDrop),P(document,"selectstart",this)},_onDrop:function(t){var a=this.el,s=this.options;if(K=tt(y),yt=tt(y,s.draggable),X("drop",this,{evt:t}),H=y&&y.parentNode,K=tt(y),yt=tt(y,s.draggable),T.eventCanceled){this._nulling();return}zt=!1,pe=!1,te=!1,clearInterval(this._loopId),clearTimeout(this._dragStartTimer),ra(this.cloneId),ra(this._dragStartId),this.nativeDraggable&&(P(document,"drop",this),P(a,"dragstart",this._onDragStart)),this._offMoveEvents(),this._offUpEvents(),Jt&&E(document.body,"user-select",""),E(y,"transform",""),t&&(Xt&&(t.cancelable&&t.preventDefault(),!s.dropBubble&&t.stopPropagation()),L&&L.parentNode&&L.parentNode.removeChild(L),(I===H||V&&V.lastPutMode!=="clone")&&O&&O.parentNode&&O.parentNode.removeChild(O),y&&(this.nativeDraggable&&P(y,"dragend",this),Xe(y),y.style["will-change"]="",Xt&&!zt&&Q(y,V?V.options.ghostClass:this.options.ghostClass,!1),Q(y,this.options.chosenClass,!1),j({sortable:this,name:"unchoose",toEl:H,newIndex:null,newDraggableIndex:null,originalEvent:t}),I!==H?(K>=0&&(j({rootEl:H,name:"add",toEl:H,fromEl:I,originalEvent:t}),j({sortable:this,name:"remove",toEl:H,originalEvent:t}),j({rootEl:H,name:"sort",toEl:H,fromEl:I,originalEvent:t}),j({sortable:this,name:"sort",toEl:H,originalEvent:t})),V&&V.save()):K!==It&&K>=0&&(j({sortable:this,name:"update",toEl:H,originalEvent:t}),j({sortable:this,name:"sort",toEl:H,originalEvent:t})),T.active&&((K==null||K===-1)&&(K=It,yt=Kt),j({sortable:this,name:"end",toEl:H,originalEvent:t}),this.save()))),this._nulling()},_nulling:function(){X("nulling",this),I=y=H=L=_t=O=ve=wt=Lt=st=Xt=K=yt=It=Kt=Ct=Zt=V=he=T.dragged=T.ghost=T.clone=T.active=null;var t=this.el;ke.forEach(function(a){t.contains(a)&&(a.checked=!0)}),ke.length=je=Fe=0},handleEvent:function(t){switch(t.type){case"drop":case"dragend":this._onDrop(t);break;case"dragenter":case"dragover":y&&(this._onDragOver(t),yi(t));break;case"selectstart":t.preventDefault();break}},toArray:function(){for(var t=[],a,s=this.el.children,n=0,i=s.length,o=this.options;n<i;n++)a=s[n],nt(a,o.draggable,this.el,!1)&&t.push(a.getAttribute(o.dataIdAttr)||Ti(a));return t},sort:function(t,a){var s={},n=this.el;this.toArray().forEach(function(i,o){var h=n.children[o];nt(h,this.options.draggable,n,!1)&&(s[i]=h)},this),a&&this.captureAnimationState(),t.forEach(function(i){s[i]&&(n.removeChild(s[i]),n.appendChild(s[i]))}),a&&this.animateAll()},save:function(){var t=this.options.store;t&&t.set&&t.set(this)},closest:function(t,a){return nt(t,a||this.options.draggable,this.el,!1)},option:function(t,a){var s=this.options;if(a===void 0)return s[t];var n=ie.modifyOption(this,t,a);typeof n<"u"?s[t]=n:s[t]=a,t==="group"&&Ds(s)},destroy:function(){X("destroy",this);var t=this.el;t[W]=null,P(t,"mousedown",this._onTapStart),P(t,"touchstart",this._onTapStart),P(t,"pointerdown",this._onTapStart),this.nativeDraggable&&(P(t,"dragover",this),P(t,"dragenter",this)),Array.prototype.forEach.call(t.querySelectorAll("[draggable]"),function(a){a.removeAttribute("draggable")}),this._onDrop(),this._disableDelayedDragEvents(),Se.splice(Se.indexOf(this.el),1),this.el=t=null},_hideClone:function(){if(!wt){if(X("hideClone",this),T.eventCanceled)return;E(O,"display","none"),this.options.removeCloneOnHide&&O.parentNode&&O.parentNode.removeChild(O),wt=!0}},_showClone:function(t){if(t.lastPutMode!=="clone"){this._hideClone();return}if(wt){if(X("showClone",this),T.eventCanceled)return;y.parentNode==I&&!this.options.group.revertClone?I.insertBefore(O,y):_t?I.insertBefore(O,_t):I.appendChild(O),this.options.group.revertClone&&this.animate(y,O),E(O,"display",""),wt=!1}}};function yi(e){e.dataTransfer&&(e.dataTransfer.dropEffect="move"),e.cancelable&&e.preventDefault()}function me(e,t,a,s,n,i,o,h){var p,d=e[W],g=d.options.onMove,v;return window.CustomEvent&&!mt&&!ne?p=new CustomEvent("move",{bubbles:!0,cancelable:!0}):(p=document.createEvent("Event"),p.initEvent("move",!0,!0)),p.to=t,p.from=e,p.dragged=a,p.draggedRect=s,p.related=n||t,p.relatedRect=i||R(t),p.willInsertAfter=h,p.originalEvent=o,e.dispatchEvent(p),g&&(v=g.call(d,p,o)),v}function Xe(e){e.draggable=!1}function wi(){ia=!1}function $i(e,t,a){var s=R(Nt(a.el,0,a.options,!0)),n=As(a.el,a.options,L),i=10;return t?e.clientX<n.left-i||e.clientY<s.top&&e.clientX<s.right:e.clientY<n.top-i||e.clientY<s.bottom&&e.clientX<s.left}function Si(e,t,a){var s=R(ba(a.el,a.options.draggable)),n=As(a.el,a.options,L),i=10;return t?e.clientX>n.right+i||e.clientY>s.bottom&&e.clientX>s.left:e.clientY>n.bottom+i||e.clientX>s.right&&e.clientY>s.top}function ki(e,t,a,s,n,i,o,h){var p=s?e.clientY:e.clientX,d=s?a.height:a.width,g=s?a.top:a.left,v=s?a.bottom:a.right,f=!1;if(!o){if(h&&ge<d*n){if(!te&&(Zt===1?p>g+d*i/2:p<v-d*i/2)&&(te=!0),te)f=!0;else if(Zt===1?p<g+ge:p>v-ge)return-Zt}else if(p>g+d*(1-n)/2&&p<v-d*(1-n)/2)return Ei(t)}return f=f||o,f&&(p<g+d*i/2||p>v-d*i/2)?p>g+d/2?1:-1:0}function Ei(e){return tt(y)<tt(e)?1:-1}function Ti(e){for(var t=e.tagName+e.className+e.src+e.href+e.textContent,a=t.length,s=0;a--;)s+=t.charCodeAt(a);return s.toString(36)}function Li(e){ke.length=0;for(var t=e.getElementsByTagName("input"),a=t.length;a--;){var s=t[a];s.checked&&ke.push(s)}}function be(e){return setTimeout(e,0)}function ra(e){return clearTimeout(e)}ze&&C(document,"touchmove",function(e){(T.active||zt)&&e.cancelable&&e.preventDefault()});T.utils={on:C,off:P,css:E,find:Ls,is:function(t,a){return!!nt(t,a,t,!1)},extend:li,throttle:Ms,closest:nt,toggleClass:Q,clone:xs,index:tt,nextTick:be,cancelNextTick:ra,detectDirection:Cs,getChild:Nt,expando:W};T.get=function(e){return e[W]};T.mount=function(){for(var e=arguments.length,t=new Array(e),a=0;a<e;a++)t[a]=arguments[a];t[0].constructor===Array&&(t=t[0]),t.forEach(function(s){if(!s.prototype||!s.prototype.constructor)throw"Sortable: Mounted plugin must be a constructor function, not ".concat({}.toString.call(s));s.utils&&(T.utils=lt(lt({},T.utils),s.utils)),ie.mount(s)})};T.create=function(e,t){return new T(e,t)};T.version=ri;var N=[],Wt,oa,la=!1,We,Ge,Ee,Gt;function Mi(){function e(){this.defaults={scroll:!0,forceAutoScrollFallback:!1,scrollSensitivity:30,scrollSpeed:10,bubbleScroll:!0};for(var t in this)t.charAt(0)==="_"&&typeof this[t]=="function"&&(this[t]=this[t].bind(this))}return e.prototype={dragStarted:function(a){var s=a.originalEvent;this.sortable.nativeDraggable?C(document,"dragover",this._handleAutoScroll):this.options.supportPointer?C(document,"pointermove",this._handleFallbackAutoScroll):s.touches?C(document,"touchmove",this._handleFallbackAutoScroll):C(document,"mousemove",this._handleFallbackAutoScroll)},dragOverCompleted:function(a){var s=a.originalEvent;!this.options.dragOverBubble&&!s.rootEl&&this._handleAutoScroll(s)},drop:function(){this.sortable.nativeDraggable?P(document,"dragover",this._handleAutoScroll):(P(document,"pointermove",this._handleFallbackAutoScroll),P(document,"touchmove",this._handleFallbackAutoScroll),P(document,"mousemove",this._handleFallbackAutoScroll)),Wa(),ye(),ci()},nulling:function(){Ee=oa=Wt=la=Gt=We=Ge=null,N.length=0},_handleFallbackAutoScroll:function(a){this._handleAutoScroll(a,!0)},_handleAutoScroll:function(a,s){var n=this,i=(a.touches?a.touches[0]:a).clientX,o=(a.touches?a.touches[0]:a).clientY,h=document.elementFromPoint(i,o);if(Ee=a,s||this.options.forceAutoScrollFallback||ne||mt||Jt){Je(a,this.options,h,s);var p=St(h,!0);la&&(!Gt||i!==We||o!==Ge)&&(Gt&&Wa(),Gt=setInterval(function(){var d=St(document.elementFromPoint(i,o),!0);d!==p&&(p=d,ye()),Je(a,n.options,d,s)},10),We=i,Ge=o)}else{if(!this.options.bubbleScroll||St(h,!0)===rt()){ye();return}Je(a,this.options,St(h,!1),!1)}}},ft(e,{pluginName:"scroll",initializeByDefault:!0})}function ye(){N.forEach(function(e){clearInterval(e.pid)}),N=[]}function Wa(){clearInterval(Gt)}var Je=Ms(function(e,t,a,s){if(t.scroll){var n=(e.touches?e.touches[0]:e).clientX,i=(e.touches?e.touches[0]:e).clientY,o=t.scrollSensitivity,h=t.scrollSpeed,p=rt(),d=!1,g;oa!==a&&(oa=a,ye(),Wt=t.scroll,g=t.scrollFn,Wt===!0&&(Wt=St(a,!0)));var v=0,f=Wt;do{var m=f,$=R(m),x=$.top,_=$.bottom,A=$.left,k=$.right,D=$.width,z=$.height,G=void 0,U=void 0,Et=m.scrollWidth,Yt=m.scrollHeight,J=E(m),Vt=m.scrollLeft,gt=m.scrollTop;m===p?(G=D<Et&&(J.overflowX==="auto"||J.overflowX==="scroll"||J.overflowX==="visible"),U=z<Yt&&(J.overflowY==="auto"||J.overflowY==="scroll"||J.overflowY==="visible")):(G=D<Et&&(J.overflowX==="auto"||J.overflowX==="scroll"),U=z<Yt&&(J.overflowY==="auto"||J.overflowY==="scroll"));var Bt=G&&(Math.abs(k-n)<=o&&Vt+D<Et)-(Math.abs(A-n)<=o&&!!Vt),dt=U&&(Math.abs(_-i)<=o&&gt+z<Yt)-(Math.abs(x-i)<=o&&!!gt);if(!N[v])for(var Tt=0;Tt<=v;Tt++)N[Tt]||(N[Tt]={});(N[v].vx!=Bt||N[v].vy!=dt||N[v].el!==m)&&(N[v].el=m,N[v].vx=Bt,N[v].vy=dt,clearInterval(N[v].pid),(Bt!=0||dt!=0)&&(d=!0,N[v].pid=setInterval((function(){s&&this.layer===0&&T.active._onTouchMove(Ee);var jt=N[this.layer].vy?N[this.layer].vy*h:0,bt=N[this.layer].vx?N[this.layer].vx*h:0;typeof g=="function"&&g.call(T.dragged.parentNode[W],bt,jt,e,Ee,N[this.layer].el)!=="continue"||_s(N[this.layer].el,bt,jt)}).bind({layer:v}),24))),v++}while(t.bubbleScroll&&f!==p&&(f=St(f,!1)));la=d}},30),Is=function(t){var a=t.originalEvent,s=t.putSortable,n=t.dragEl,i=t.activeSortable,o=t.dispatchSortableEvent,h=t.hideGhostForTarget,p=t.unhideGhostForTarget;if(a){var d=s||i;h();var g=a.changedTouches&&a.changedTouches.length?a.changedTouches[0]:a,v=document.elementFromPoint(g.clientX,g.clientY);p(),d&&!d.el.contains(v)&&(o("spill"),this.onSpill({dragEl:n,putSortable:s}))}};function ya(){}ya.prototype={startIndex:null,dragStart:function(t){var a=t.oldDraggableIndex;this.startIndex=a},onSpill:function(t){var a=t.dragEl,s=t.putSortable;this.sortable.captureAnimationState(),s&&s.captureAnimationState();var n=Nt(this.sortable.el,this.startIndex,this.options);n?this.sortable.el.insertBefore(a,n):this.sortable.el.appendChild(a),this.sortable.animateAll(),s&&s.animateAll()},drop:Is};ft(ya,{pluginName:"revertOnSpill"});function wa(){}wa.prototype={onSpill:function(t){var a=t.dragEl,s=t.putSortable,n=s||this.sortable;n.captureAnimationState(),a.parentNode&&a.parentNode.removeChild(a),n.animateAll()},drop:Is};ft(wa,{pluginName:"removeOnSpill"});T.mount(new Mi);T.mount(wa,ya);const Os=[32,64,125,250,500,1e3,2e3,4e3,8e3,16e3],ca={flat:{name:"Ровно",gains:[0,0,0,0,0,0,0,0,0,0]},rock:{name:"Рок",gains:[5,4,2,-1,-2,0,2,3,4,5]},pop:{name:"Поп",gains:[-1,0,2,4,4,2,0,-1,-2,-3]},jazz:{name:"Джаз",gains:[4,3,1,2,-1,-1,0,2,3,4]},bass:{name:"Бас",gains:[8,7,5,2,0,-1,-2,-3,-4,-5]},vocal:{name:"Вокал",gains:[-3,-2,0,3,5,5,3,1,0,-1]},electronic:{name:"Электроника",gains:[5,4,1,0,-2,2,1,2,5,6]}},Ga="rustream.volume",Ja="rustream.eq",Qa="rustream.mode",Qe="rustream.playback.queue",Ka="rustream.playback.position";function Za(e,t){try{return JSON.parse(localStorage.getItem(e))??t}catch{return t}}class _i extends EventTarget{constructor(){super(),this.audio=new Audio,this.audio.preload="auto",this.audio.crossOrigin="anonymous",this.queue=[],this.index=-1,this.shuffle=!1,this.repeat="off",this.track=null,this.playId=null,this.scrobbled=!1,this.liveMode=!1,this.mode=Za(Qa,{shuffle:!1,repeat:"off"}),this.shuffle=!!this.mode.shuffle,this.repeat=this.mode.repeat||"off",this.volume=Number(localStorage.getItem(Ga)??80),this.audio.volume=Math.min(1,Math.max(0,this.volume/100)),this.eqState=Za(Ja,{enabled:!0,preset:"flat",gains:[...ca.flat.gains]}),this.audioContext=null,this.filters=[],this.sourceNode=null,this._lastPositionWrite=0,this._restoredPause=!1,this._bindAudio(),window.addEventListener("pagehide",()=>this._storePosition(!0))}_bindAudio(){this.audio.addEventListener("timeupdate",()=>{this._maybeScrobble(),this._storePosition(),this._emit("time")}),this.audio.addEventListener("durationchange",()=>this._emit("time")),this.audio.addEventListener("progress",()=>this._emit("buffer")),this.audio.addEventListener("loadedmetadata",()=>this._emit("time")),this.audio.addEventListener("play",()=>{!this.playId&&this.track&&this._restoredPause&&(this._restoredPause=!1,this._beginPlay(this.track)),this._storePosition(!0),this._emit("state")}),this.audio.addEventListener("pause",()=>{this._storePosition(!0),this._emit("state")}),this.audio.addEventListener("volumechange",()=>this._emit("volume")),this.audio.addEventListener("ended",()=>this._onEnded()),this.audio.addEventListener("waiting",()=>this._emit("state")),this.audio.addEventListener("playing",()=>this._emit("state")),this.audio.addEventListener("error",()=>{if(!this.track)return;const a=this.track.source==="ytm"||String(this.track.id).startsWith("ytm-")?`YouTube не отдал поток для «${this.track.title}». Проверьте, что трек доступен, и обновите cookies в профиле.`:`Не удалось воспроизвести «${this.track.title}». Файл повреждён или недоступен.`;this.dispatchEvent(new CustomEvent("error",{detail:a}))})}_emit(t){this.dispatchEvent(new CustomEvent(t))}_initAudioGraph(){if(this.audioContext)return;const t=window.AudioContext||window.webkitAudioContext;if(!t)return;this.audioContext=new t,this.sourceNode=this.audioContext.createMediaElementSource(this.audio),this.filters=Os.map(s=>{const n=this.audioContext.createBiquadFilter();return n.type="peaking",n.frequency.value=s,n.Q.value=1.1,n.gain.value=0,n});let a=this.sourceNode;for(const s of this.filters)a.connect(s),a=s;a.connect(this.audioContext.destination),this._applyEq()}_ensureRunning(){var t;this._initAudioGraph(),((t=this.audioContext)==null?void 0:t.state)==="suspended"&&this.audioContext.resume().catch(()=>{})}_applyEq(){this.filters.length&&this.filters.forEach((t,a)=>{t.gain.value=this.eqState.enabled&&this.eqState.gains[a]||0})}setEqEnabled(t){this.eqState.enabled=t,this._persistEq(),this._applyEq(),this._emit("eq")}setEqGain(t,a){this.eqState.gains[t]=Number(a),this.eqState.preset="custom",this._persistEq(),this._applyEq(),this._emit("eq")}applyEqPreset(t){const a=ca[t];a&&(this.eqState.preset=t,this.eqState.gains=[...a.gains],this._persistEq(),this._applyEq(),this._emit("eq"))}resetEq(){this.applyEqPreset("flat")}_persistEq(){localStorage.setItem(Ja,JSON.stringify(this.eqState))}async playTracks(t,a=0,{shuffle:s=!1}={}){t!=null&&t.length&&(this._finalizePlay(!1),this.queue=[...t],s&&(this.shuffle=!0,this._persistMode()),this.index=Math.min(Math.max(0,a),this.queue.length-1),this._storeQueue(),await this._load(this.queue[this.index],!0))}enqueue(t){return t!=null&&t.length?(this.queue.push(...t),this._storeQueue(),this._emit("queue"),t.length):0}async playAt(t){t<0||t>=this.queue.length||(this.index=t,this._storeQueue(),await this._load(this.queue[t],!0))}async _load(t,a){if(t&&(this._restoredPause=!1,this._finalizePlay(!1),this.track=t,this.audio.src=Re(t.id),this._beginPlay(t),this._updateMediaSession(t),this.dispatchEvent(new CustomEvent("track",{detail:t})),a)){this._ensureRunning();try{await this.audio.play()}catch{}}}async toggle(){this.track&&(this._ensureRunning(),this.audio.paused?await this.audio.play().catch(()=>{}):this.audio.pause())}pause(){this.audio.pause()}async next(t=!1){if(!this.queue.length)return;if(t&&this.repeat==="one"){this.audio.currentTime=0,await this.audio.play().catch(()=>{});return}let a;if(this.shuffle?a=this.queue.length>1?this._randomIndex():this.index:a=this.index+1,a>=this.queue.length)if(this.repeat==="all")a=0;else{this.audio.pause();return}!t&&this.track&&this.dispatchEvent(new CustomEvent("skip",{detail:this.track})),await this.playAt(a)}async previous(){if(!this.queue.length)return;if(this.audio.currentTime>3){this.audio.currentTime=0;return}const t=this.index>0?this.index-1:this.queue.length-1;this.track&&this.dispatchEvent(new CustomEvent("skip",{detail:this.track})),await this.playAt(t)}moveInQueue(t,a){if(t===a||t<0||a<0||t>=this.queue.length||a>=this.queue.length)return;const[s]=this.queue.splice(t,1);this.queue.splice(a,0,s),this.index===t?this.index=a:t<this.index&&a>=this.index?this.index--:t>this.index&&a<=this.index&&this.index++,this._storeQueue(),this._emit("queue")}_randomIndex(){if(this.queue.length<=1)return this.index;let t=this.index;for(;t===this.index;)t=Math.floor(Math.random()*this.queue.length);return t}async _onEnded(){if(this._finalizePlay(!0),this.track&&this.dispatchEvent(new CustomEvent("finish",{detail:this.track})),this.repeat==="one"){this.audio.currentTime=0,this._beginPlay(this.track),await this.audio.play().catch(()=>{});return}if(this.index>=this.queue.length-1&&this.repeat==="off"&&!this.shuffle){this._emit("state"),this._emit("queueend");return}await this.next(!0)}async _beginPlay(t){this.playId=null,this.scrobbled=!1;try{const a=await Dn(t.id);this.playId=(a==null?void 0:a.playId)||null}catch{}}_maybeScrobble(){if(!this.playId||this.scrobbled)return;const t=this.audio.duration;!Number.isFinite(t)||t<30||(this.audio.currentTime>=t/2||this.audio.currentTime>=240)&&(this.scrobbled=!0,Na(this.playId,Math.round(this.audio.currentTime*1e3),!0).catch(()=>{}))}_finalizePlay(t){if(!this.playId)return;const a=this.playId;this.playId=null,Na(a,Math.round((this.audio.currentTime||0)*1e3),t).catch(()=>{})}appendTracks(t){t!=null&&t.length&&(this.queue.push(...t),this._storeQueue())}toggleShuffle(){this.shuffle=!this.shuffle,this._persistMode(),this._emit("mode")}cycleRepeat(){const t=["off","all","one"];this.repeat=t[(t.indexOf(this.repeat)+1)%t.length],this._persistMode(),this._emit("mode")}_persistMode(){localStorage.setItem(Qa,JSON.stringify({shuffle:this.shuffle,repeat:this.repeat}))}seekTo(t){const a=this.audio.duration;!Number.isFinite(a)||a<=0||(this.audio.currentTime=Math.min(100,Math.max(0,t))/100*a,this._emit("time"))}seekToSeconds(t){const a=this.audio.duration;!Number.isFinite(a)||a<=0||(this.audio.currentTime=Math.min(a,Math.max(0,t)),this._emit("time"))}removeAt(t){t<0||t>=this.queue.length||t===this.index||(this.queue.splice(t,1),t<this.index&&(this.index-=1),this._storeQueue())}seekBy(t){Number.isFinite(this.audio.duration)&&(this.audio.currentTime=Math.min(this.audio.duration,Math.max(0,this.audio.currentTime+t)),this._emit("time"))}setVolume(t){this.volume=Number(t),this.audio.volume=Math.min(1,Math.max(0,this.volume/100)),this.volume>0&&(this.audio.muted=!1),localStorage.setItem(Ga,String(this.volume))}toggleMute(){this.audio.muted=!this.audio.muted,this._emit("volume")}get currentTime(){return this.audio.currentTime||0}get duration(){return Number.isFinite(this.audio.duration)?this.audio.duration:0}get paused(){return this.audio.paused}get volumePercent(){return this.audio.muted?0:Math.round(this.audio.volume*100)}get buffered(){const t=this.duration;if(!t)return{end:0,percent:0,ahead:0};const a=this.audio.currentTime;let s=0;for(let n=0;n<this.audio.buffered.length;n+=1)this.audio.buffered.start(n)<=a+.5&&(s=Math.max(s,this.audio.buffered.end(n)));return{end:s,percent:Math.min(100,s/t*100),ahead:Math.max(0,s-a)}}estimatedBufferedBytes(){var a;const t=((a=this.track)==null?void 0:a.bitRate)||0;return t?t*1e3*this.buffered.ahead/8:0}_storeQueue(){try{const t={queue:this.queue,index:this.index,liveMode:!!this.liveMode,updatedAt:Date.now()};localStorage.setItem(Qe,JSON.stringify(t))}catch{}}setLiveMode(t){this.liveMode=!!t,this._storeQueue()}_storePosition(t=!1){if(!this.track)return;const a=Date.now();if(!(!t&&a-this._lastPositionWrite<2e3)){this._lastPositionWrite=a;try{localStorage.setItem(Ka,JSON.stringify({trackId:this.track.id,position:this.currentTime||0,paused:this.audio.paused,updatedAt:a}))}catch{}}}snapshotState(){return{queue:this.queue,index:this.index,liveMode:this.liveMode,position:Math.max(0,Math.floor(Number(this.audio.currentTime)||0)),updatedAt:Date.now()}}localUpdatedAt(){try{const t=JSON.parse(localStorage.getItem(Qe));return Number(t==null?void 0:t.updatedAt)||0}catch{return 0}}applyRemote(t){var s;if(!((s=t==null?void 0:t.queue)!=null&&s.length)||(this.queue=t.queue,this.index=Math.min(Math.max(0,Number(t.index)||0),this.queue.length-1),this.liveMode=!!t.liveMode,this.track=this.queue[this.index],!this.track))return null;this._restoredPause=!0,this.audio.src=Re(this.track.id),this._updateMediaSession(this.track),this.dispatchEvent(new CustomEvent("track",{detail:this.track}));const a=Number(t.position)||0;if(a>1){const n=()=>{const i=this.audio.duration;(!Number.isFinite(i)||a<i-3)&&(this.audio.currentTime=a,this._emit("time"))};this.audio.readyState>=1?n():this.audio.addEventListener("loadedmetadata",n,{once:!0})}return this._storeQueue(),{track:this.track,liveMode:this.liveMode}}restore(){var s;let t=null;try{t=JSON.parse(localStorage.getItem(Qe))}catch{t=null}if(!((s=t==null?void 0:t.queue)!=null&&s.length)||Date.now()-(t.updatedAt||0)>1e3*60*60*24*7)return null;let a=null;try{a=JSON.parse(localStorage.getItem(Ka))}catch{a=null}if(this.queue=t.queue,this.index=Math.min(Math.max(0,Number(t.index)||0),this.queue.length-1),this.liveMode=!!t.liveMode,this.track=this.queue[this.index],!this.track)return null;if(this._restoredPause=!0,this.audio.src=Re(this.track.id),this._updateMediaSession(this.track),this.dispatchEvent(new CustomEvent("track",{detail:this.track})),(a==null?void 0:a.trackId)===this.track.id&&Number(a.position)>1){const n=()=>{const i=this.audio.duration;Number.isFinite(i)&&a.position<i-3&&(this.audio.currentTime=a.position,this._emit("time"))};this.audio.readyState>=1?n():this.audio.addEventListener("loadedmetadata",n,{once:!0})}return{track:this.track,liveMode:this.liveMode}}clearRestored(){this._restoredPause=!1}_updateMediaSession(t){"mediaSession"in navigator&&(navigator.mediaSession.metadata=new MediaMetadata({title:t.title||"",artist:t.artist||"",album:t.album||"",artwork:t.coverArt?[{src:$t(t.coverArt,512),sizes:"512x512",type:"image/jpeg"}]:[]}),navigator.mediaSession.setActionHandler("play",()=>this.toggle()),navigator.mediaSession.setActionHandler("pause",()=>this.toggle()),navigator.mediaSession.setActionHandler("previoustrack",()=>this.previous()),navigator.mediaSession.setActionHandler("nexttrack",()=>this.next()))}}function ut(e){if(!Number.isFinite(e)||e<0)return"0:00";const t=Math.floor(e/60),a=Math.floor(e%60);return`${t}:${String(a).padStart(2,"0")}`}function Hs(e){const t=Math.round(e/6e4),a=Math.floor(t/60);return a>0?`${a} ч ${t%60} мин`:`${t} мин`}function Te(e){if(!e)return"0 Б";const t=["Б","КБ","МБ","ГБ","ТБ"];let a=e,s=0;for(;a>=1024&&s<t.length-1;)a/=1024,s+=1;return`${a>=10||s===0?Math.round(a):a.toFixed(1)} ${t[s]}`}const Ns={batch:20,threshold:5,baseBackoffMs:1e4,maxBackoffMs:6e4};function Rs(e,t){const a=Number(e)||0,s=Number.isFinite(t)?t:-1;return Math.max(0,a-s-1)}function Ys(e,t){const a=new Set((e||[]).map(s=>s==null?void 0:s.id).filter(Boolean));return(t||[]).filter(s=>(s==null?void 0:s.id)&&!a.has(s.id))}class xi{constructor({fetchNext:t,getQueue:a,append:s,now:n=()=>Date.now(),settings:i=Ns}){this.fetchNext=t,this.getQueue=a,this.append=s,this.now=n,this.settings=i,this.reset()}reset(){this.loading=!1,this.clearBackoff()}clearBackoff(){this.failures=0,this.nextAttemptAt=0}available(){return!this.loading&&this.now()>=this.nextAttemptAt}async onTrackChange(t){if(!this.available()||Rs(this.getQueue().length,t)>this.settings.threshold)return 0;this.loading=!0;try{const a=await this.fetchNext(this.settings.batch),s=Ys(this.getQueue(),a);return s.length&&this.append(s),this.clearBackoff(),s.length}catch(a){this.failures+=1;const s=Math.min(this.settings.baseBackoffMs*2**(this.failures-1),this.settings.maxBackoffMs);throw this.nextAttemptAt=this.now()+s,a}finally{this.loading=!1}}}const u=new _i,Ai=document.getElementById("app"),r={currentTracks:[],favorites:new Set,dislikes:new Set,favoriteAlbums:new Set,theme:"violet",lyrics:null,lyricsTrackId:null,lyricsRefresh:!1,lyricsActiveKey:null,npTab:"lyrics",npOpen:!1,allTracks:null,artists:null,albums:null,stats:null,playlists:null,me:null,meStats:null,authConfig:null,lastfmConfig:null,liveMode:!1,liveSessionId:null,liveMixes:[],renderSeq:0},S={artists:null,albums:null,tracks:null,stats:null,playlists:null,favorites:null,ratings:null,recent:null,meStats:null,liveMixes:null};Ai.innerHTML=`
  <div class="ambient" aria-hidden="true">
    <span class="blob blob-a"></span>
    <span class="blob blob-b"></span>
    <span class="blob blob-c"></span>
    <span class="grain"></span>
  </div>

  <header class="topbar">
    <a class="brand" href="#/home" aria-label="Rustream — на главную">
      <span class="brand-mark">${l("wave")}</span>
      <span class="brand-name">Rustream</span>
    </a>

    <label class="searchbox">
      ${l("search")}
      <input id="search-input" type="search" placeholder="Артисты, альбомы, треки…" autocomplete="off" />
      <kbd>Ctrl K</kbd>
    </label>

    <div class="topbar-actions">
      <button class="icon-btn" id="rescan-btn" title="Пересканировать библиотеку">${l("refresh")}</button>
      <button class="now-playing-pill" id="np-pill" title="Открыть плеер">
        ${l("wave")}<span>Сейчас играет</span>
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
        <a href="#/home" data-nav="home" class="nav-item"><span class="nav-icon">${l("home")}</span><span class="nav-label">Главная</span></a>
        <a href="#/search" data-nav="search" class="nav-item"><span class="nav-icon">${l("search")}</span><span class="nav-label">Поиск</span></a>
        <a href="#/live" data-nav="live" class="nav-item"><span class="nav-icon">${l("radio")}</span><span class="nav-label">Live</span></a>
        <a href="#/ytm" data-nav="ytm" class="nav-item"><span class="nav-icon">${l("ytm")}</span><span class="nav-label">YouTube Music</span></a>
      </div>
      <div class="nav-group">
        <div class="nav-group-label">Медиатека</div>
        <a href="#/library" data-nav="library" class="nav-item"><span class="nav-icon">${l("album")}</span><span class="nav-label">Обзор</span></a>
        <a href="#/artists" data-nav="artists" class="nav-item"><span class="nav-icon">${l("person")}</span><span class="nav-label">Артисты</span></a>
        <a href="#/albums" data-nav="albums" class="nav-item"><span class="nav-icon">${l("album")}</span><span class="nav-label">Альбомы</span></a>
        <a href="#/tracks" data-nav="tracks" class="nav-item"><span class="nav-icon">${l("music")}</span><span class="nav-label">Треки</span></a>
        <a href="#/playlists" data-nav="playlists" class="nav-item"><span class="nav-icon">${l("playlist")}</span><span class="nav-label">Плейлисты</span></a>
        <a href="#/favorites" data-nav="favorites" class="nav-item"><span class="nav-icon">${l("heart")}</span><span class="nav-label">Избранное</span></a>
      </div>
      <div class="nav-group">
        <div class="nav-group-label">Вы</div>
        <a href="#/stats" data-nav="stats" class="nav-item"><span class="nav-icon">${l("chart")}</span><span class="nav-label">Статистика</span></a>
        <a href="#/profile" data-nav="profile" class="nav-item"><span class="nav-icon">${l("person")}</span><span class="nav-label">Профиль</span></a>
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
        <span class="cover-fallback">${l("music")}</span>
        <img id="pb-cover-img" alt="" />
        <span class="pb-cover-overlay">${l("play")}</span>
      </button>
      <div class="pb-meta" data-action="nowplaying" title="Открыть плеер">
        <div class="pb-title" id="pb-title">Ничего не играет</div>
        <div class="pb-artist" id="pb-artist">Выберите трек</div>
      </div>
      <button class="icon-btn like-btn" id="pb-like" data-action="like-current" title="В избранное">${l("heartOutline")}</button>
      <button class="icon-btn dislike-btn" id="pb-dislike" data-action="dislike-current" title="Не нравится">${l("thumbDownOutline")}</button>
    </div>

    <div class="pb-center">
      <div class="pb-controls">
        <button class="icon-btn" id="shuffle-btn" data-action="shuffle" title="Перемешать">${l("shuffle")}</button>
        <button class="icon-btn" data-action="prev" title="Предыдущий">${l("prev")}</button>
        <button class="play-btn" id="play-btn" data-action="toggle" title="Играть">${l("play")}</button>
        <button class="icon-btn" data-action="next" title="Следующий">${l("next")}</button>
        <button class="icon-btn" id="repeat-btn" data-action="repeat" title="Повтор">${l("repeat")}</button>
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
      <button class="icon-btn" id="lyrics-btn" data-action="open-lyrics" title="Текст песни">${l("lyrics")}</button>
      <button class="icon-btn" id="eq-btn" data-action="open-eq" title="Эквалайзер">${l("equalizer")}</button>
      <button class="icon-btn" id="queue-btn" data-action="open-queue" title="Очередь">${l("queue")}</button>
      <div class="volume">
        <button class="icon-btn" id="volume-btn" data-action="mute" title="Звук">${l("volumeUp")}</button>
        <input type="range" id="volume" min="0" max="100" value="${u.volumePercent}" aria-label="Громкость" />
      </div>
    </div>
  </footer>

  <nav class="tabbar" aria-label="Основное меню">
    <a href="#/home" data-tab="home" class="tab-item"><span class="tab-icon">${l("home")}</span><span class="tab-label">Главная</span></a>
    <a href="#/search" data-tab="search" class="tab-item"><span class="tab-icon">${l("search")}</span><span class="tab-label">Поиск</span></a>
    <a href="#/library" data-tab="library" class="tab-item"><span class="tab-icon">${l("album")}</span><span class="tab-label">Медиатека</span></a>
    <a href="#/profile" data-tab="profile" class="tab-item"><span class="tab-icon">${l("person")}</span><span class="tab-label">Профиль</span></a>
  </nav>

  <div class="np" id="np" hidden>
    <div class="np-backdrop" data-action="close-np"></div>
    <div class="np-sheet" role="dialog" aria-modal="true" aria-label="Плеер">
      <div class="np-grabber"></div>
      <div class="np-head">
        <button class="icon-btn" data-action="close-np" title="Свернуть">${l("close")}</button>
        <div class="np-tabs">
          <button class="np-tab" data-np-tab="lyrics">${l("lyrics")}<span>Текст</span></button>
          <button class="np-tab" data-np-tab="eq">${l("equalizer")}<span>Эквалайзер</span></button>
          <button class="np-tab" data-np-tab="queue">${l("queue")}<span>Очередь</span></button>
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
          <span class="icon" id="np-volume-icon">${l("volumeUp")}</span>
          <input id="np-volume" type="range" min="0" max="100" value="${u.volumePercent}" aria-label="Громкость" />
        </div>
      </div>
    </div>
  </div>

  <div id="auth-screen" class="auth-screen" hidden>
    <div class="auth-card">
      <div class="auth-brand">
        <span class="brand-mark">${l("wave")}</span>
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
              <button class="reveal-btn" type="button" data-action="toggle-password" data-target="login-password" aria-label="Показать пароль">${l("eye")}</button>
            </span>
          </label>
          <button class="btn primary full" type="submit" id="login-submit">${l("wave")} Войти</button>
          <p class="auth-error" id="login-error" role="alert"></p>
        </form>
        <button class="text-link auth-switch" type="button" id="auth-toggle-register">${l("ticket")} У меня есть приглашение</button>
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
              <button class="reveal-btn" type="button" data-action="toggle-password" data-target="register-password" aria-label="Показать пароль">${l("eye")}</button>
            </span>
            <small class="field-error" id="register-password-error" role="alert"></small>
          </label>
          <button class="btn primary full" type="submit" id="register-submit">${l("sparkle")} Зарегистрироваться</button>
          <p class="auth-error" id="register-error" role="alert"></p>
        </form>
        <button class="text-link auth-switch" type="button" id="auth-toggle-login">${l("back")} У меня уже есть аккаунт</button>
      </div>
    </div>
  </div>

  <div id="modal-root"></div>
  <div id="toast" class="toast" role="status" aria-live="polite"></div>
`;const c=(e,t=document)=>t.querySelector(e),at=(e,t=document)=>[...t.querySelectorAll(e)];function b(e){return String(e??"").replace(/&/g,"&amp;").replace(/</g,"&lt;").replace(/>/g,"&gt;").replace(/"/g,"&quot;").replace(/'/g,"&#39;")}function $a(e){const t=String(e||"?").trim().split(/\s+/).filter(Boolean);return t.length?t.length===1?t[0].slice(0,2).toUpperCase():(t[0][0]+t[1][0]).toUpperCase():"?"}function ee(){var e,t;return((e=r.me)==null?void 0:e.displayName)||((t=r.me)==null?void 0:t.username)||"Аккаунт"}function Vs(e){return(e==null?void 0:e.status)===401}function pt(e){return Vs(e)?(xt(),!0):!1}function vt(e,{size:t=400,alt:a="",className:s=""}={}){return`<span class="cover ${s}">
    <span class="cover-fallback">${l("music")}</span>
    ${e?`<img src="${$t(e,t)}" alt="${b(a)}" loading="lazy" decoding="async" />`:""}
  </span>`}function Bs(e,t={}){return e.id==="ytm"?`<span class="cover"><span class="cover-fallback">${l("ytm")}</span></span>`:vt(e.coverArt||e.id,t)}function w(e,t="info"){const a=c("#toast");a.textContent=e,a.className=`toast show ${t}`,clearTimeout(w._timer),w._timer=setTimeout(()=>{a.className="toast"},t==="error"?6e3:3200)}function F(){r.ytmPage=null,c("#view").innerHTML=`
    <div class="page">
      <div class="skeleton skeleton-title"></div>
      <div class="grid cards">
        ${Array.from({length:8}).map(()=>`<div class="card skeleton-card">
              <div class="skeleton skeleton-cover"></div>
              <div class="skeleton skeleton-line"></div>
              <div class="skeleton skeleton-line short"></div>
            </div>`).join("")}
      </div>
    </div>`}function Pi(e){c("#view").innerHTML=`
    <div class="page">
      <div class="empty-state">
        <span class="empty-icon">${l("wave")}</span>
        <h2>Что-то пошло не так</h2>
        <p>${b(e)}</p>
        <button class="btn tonal" data-action="reload">Попробовать снова</button>
      </div>
    </div>`}function kt(e,t,{actions:a="",eyebrow:s=""}={}){return`<header class="page-head">
    <div>
      ${s?`<div class="eyebrow">${b(s)}</div>`:""}
      <h1>${b(e)}</h1>
      ${t?`<p class="muted">${t}</p>`:""}
    </div>
    ${a?`<div class="page-actions">${a}</div>`:""}
  </header>`}function re(e){return`<article class="card" data-action="open" data-href="#/album/${e.id}" tabindex="0">
    <div class="card-cover">${vt(e.coverArt||e.id,{alt:e.name})}</div>
    <div class="card-body">
      <div class="card-title">${b(e.name)}</div>
      <div class="card-sub">${b(e.artist||"Неизвестный артист")}${e.year?` · ${e.year}`:""}</div>
    </div>
    <button class="card-play" data-action="play-album" data-id="${e.id}" title="Слушать альбом">${l("play")}</button>
  </article>`}function Sa(e){return`<article class="card artist-card" data-action="open" data-href="#/artist/${e.id}" tabindex="0">
    <div class="card-cover round">${Bs(e,{alt:e.name})}</div>
    <div class="card-body">
      <div class="card-title">${b(e.name)}</div>
      <div class="card-sub">${e.albumCount??0} ${Y(e.albumCount??0,"альбом","альбома","альбомов")}</div>
    </div>
  </article>`}function Y(e,t,a,s){const n=e%10,i=e%100;return n===1&&i!==11?t:n>=2&&n<=4&&(i<12||i>14)?a:s}function ka(e){return(e==null?void 0:e.source)==="ytm"||String((e==null?void 0:e.id)||"").startsWith("ytm-")}function js(e){return ka(e)?'<span class="track-badge ytm" title="Источник: YouTube Music">YT</span>':`<span class="track-badge">${b(((e==null?void 0:e.suffix)||"flac").toUpperCase())}</span>`}function Ci(e,t,{showAlbum:a=!0,showCover:s=!1,playlistId:n=null,rowAction:i="play-row",rowList:o=null}={}){var g;const h=((g=u.track)==null?void 0:g.id)===e.id,p=r.favorites.has(e.id),d=e.track&&e.track>0?e.track:t+1;return`<div class="track-row ${h?"playing":""} ${s?"has-cover":""}" data-action="${i}" data-index="${t}" data-track-id="${b(e.id)}" ${o?`data-list="${o}"`:""} tabindex="0">
    <div class="track-index">
      <span class="track-num">${d}</span>
      <span class="track-eq"><i></i><i></i><i></i></span>
    </div>
    ${s?`<span class="track-cover">${vt(e.coverArt||e.albumId,{size:80})}</span>`:""}
    <div class="track-main">
      <div class="track-title">${b(e.title)}</div>
      <div class="track-sub">${b(e.artist||"")}${a&&e.album?` · ${b(e.album)}`:""}</div>
    </div>
    ${js(e)}
    <span class="track-duration">${ut(e.duration)}</span>
    <button class="icon-btn row-btn like ${p?"active":""}" data-action="like" data-id="${e.id}" title="В избранное">${l(p?"heart":"heartOutline")}</button>
    <button class="icon-btn row-btn dislike ${r.dislikes.has(e.id)?"active":""}" data-action="dislike" data-id="${e.id}" title="Не нравится">${l(r.dislikes.has(e.id)?"thumbDown":"thumbDownOutline")}</button>
    ${n?`<button class="icon-btn row-btn" data-action="remove-from-playlist" data-playlist="${n}" data-index="${t}" title="Убрать из плейлиста">${l("delete")}</button>`:`<button class="icon-btn row-btn" data-action="add-to-playlist" data-id="${e.id}" title="Добавить в плейлист">${l("add")}</button>`}
  </div>`}function ot(e,t={}){return e.length?`<div class="track-list">${e.map((a,s)=>Ci(a,s,t)).join("")}</div>`:'<div class="empty-inline">Треков пока нет</div>'}const da="#/home",Di="Rustream — твоя музыка";function zi(){const e=location.hash.replace(/^#/,"")||"/home",[t,a=""]=e.split("?");return{parts:t.split("/").filter(Boolean),params:new URLSearchParams(a)}}const qi={artist:"artists",album:"albums",playlist:"playlists"},Ii=new Set(["library","artists","albums","tracks","playlists","favorites","stats"]),ts={index:"home",yt:"ytm",favourite:"favorites",song:"tracks"},Oi={home:"Главная",live:"Live",search:"Поиск",library:"Медиатека",artists:"Артисты",albums:"Альбомы",tracks:"Треки",playlists:"Плейлисты",favorites:"Избранное",stats:"Статистика",profile:"Профиль",ytm:"YouTube Music"},es={home:ji,live:Ui,stats:Xi,artists:Wi,albums:Ji,tracks:Ki,playlists:Zi,favorites:ar,library:kr,profile:Tr,ytm:Lr},Ke={artist:Gi,album:Qi,playlist:er},Hi={artist:"Артист",album:"Альбом",playlist:"Плейлист"};function Ze(e){location.hash!==e&&history.replaceState(null,"",e)}function Fs(e){const t=qi[e]||e;at(".nav-item").forEach(a=>{a.classList.toggle("active",a.dataset.nav===t)}),at(".tab-item").forEach(a=>{const s=a.dataset.tab,n=s===t||s==="library"&&Ii.has(t)||s==="search"&&t==="search";a.classList.toggle("active",n)})}function Ni(e){const t=Hi[e]||Oi[e];document.title=t?`${t} — Rustream`:Di}function as(e=""){Fs(""),document.title="Страница не найдена — Rustream",c("#view").innerHTML=`
    <div class="page">
      <div class="empty-state notfound">
        <span class="empty-icon">${l("search")}</span>
        <div class="eyebrow">404</div>
        <h2>Такой страницы нет</h2>
        <p>${b(e||"Возможно, ссылка устарела или в адресе опечатка.")}</p>
        <div class="notfound-links">
          <a class="btn primary" href="${da}">${l("home")} На главную</a>
          <a class="btn tonal" href="#/library">${l("album")} Медиатека</a>
          <a class="btn glass" href="#/search">${l("search")} Поиск</a>
        </div>
      </div>
    </div>`}async function q(){const{parts:e,params:t}=zi();let a=e[0]||"home";if(ts[a]&&(a=ts[a],Ze(`#/${a}`)),a==="register")if(r.me)Ze(da),a="home";else{document.title="Регистрация — Rustream",xa(t.get("invite")||"");return}if(a==="login")if(r.me)Ze(da),a="home";else{document.title="Вход — Rustream",xt();return}if(!r.me){xt();return}if(e.length>2||Ke[a]&&!e[1]){as(e.length>2?"Лишние части в адресе страницы.":"В ссылке не указан идентификатор.");return}const s=++r.renderSeq;Fs(a),Ni(a),c("#view").scrollTop=0;try{es[a]?await es[a](s,t):a==="search"?await sr(s,t.get("q")||""):Ke[a]?await Ke[a](s,e[1]):as(`Раздел «${a}» не существует.`)}catch(n){if(console.error(n),pt(n))return;s===r.renderSeq&&Pi(n.message||"Ошибка загрузки")}}async function Ri(){return S.stats||(S.stats=await Ln()),S.stats}async function Us(){return S.artists||(S.artists=await bn()),S.artists}async function Yi(){return S.albums||(S.albums=await hs("alphabeticalByArtist",500)),S.albums}async function Ea(){if(!S.tracks){const e=await yn(500);e.sort((t,a)=>`${t.artist} ${t.album} ${String(t.track).padStart(3,"0")}`.localeCompare(`${a.artist} ${a.album} ${String(a.track).padStart(3,"0")}`,"ru")),S.tracks=e}return S.tracks}async function Xs(){if(S.favorites||(S.favorites=await Tn()),r.favorites=new Set((S.favorites.song||[]).map(e=>e.id)),r.favoriteAlbums=new Set((S.favorites.album||[]).map(e=>e.id)),!S.ratings)try{S.ratings=await xn()}catch{S.ratings={liked:[],disliked:[]}}return r.dislikes=new Set((S.ratings.disliked||[]).filter(e=>!r.favorites.has(e))),S.favorites}async function Ta(){return S.meStats||(S.meStats=await vs()),r.meStats=S.meStats,S.meStats}async function Vi(){return S.liveMixes||(S.liveMixes=await In()),r.liveMixes=S.liveMixes,S.liveMixes}async function Bi(){S.artists=null,S.albums=null,S.tracks=null,S.stats=null,S.recent=null,S.meStats=null,S.liveMixes=null,w("Библиотека обновлена"),q()}async function ji(e){var v;F();const[t,a,s,n]=await Promise.all([Ta(),S.recent?Promise.resolve(S.recent):hs("newest",12),Us(),Ea()]);if(e!==r.renderSeq)return;S.recent=a;const i=r.ytmStatus||await se().catch(()=>null);r.ytmStatus=i;let o=[];if(i!=null&&i.connected&&(o=await Ss(10).catch(()=>[])),e!==r.renderSeq)return;const h=[...n].sort(()=>Math.random()-.5).slice(0,6),p=(t.recent||[]).slice(0,6);r.lists={...r.lists||{},quick:h,recent:p},r.ytmLists={...r.ytmLists||{},history:o},r.currentTracks=n;const d=u.track,g=u.queue.length?u.queue:null;c("#view").innerHTML=`
    <div class="page home quick-home">
      <header class="page-head home-head">
        <div>
          <span class="eyebrow"><span class="live-dot"></span>${b(Fi())}, ${b(ee())}</span>
          <h1>Что послушаем?</h1>
        </div>
        <div class="head-actions">
          <button class="btn primary" data-action="play-all">${l("play")} Слушать всё</button>
          <button class="btn glass" data-action="shuffle-all">${l("shuffle")} Перемешать</button>
        </div>
      </header>

      ${d?`<section class="continue-card">
              <span class="continue-cover">${vt(d.coverArt||d.albumId,{size:120,alt:d.title})}</span>
              <span class="continue-main">
                <span class="eyebrow">Продолжить слушать</span>
                <strong>${b(d.title)}</strong>
                <small>${b(d.artist||"")}${g?` · ${u.index+1} из ${u.queue.length}`:""}</small>
              </span>
              <button class="btn primary" data-action="toggle">${l(u.paused?"play":"pause")} ${u.paused?"Продолжить":"Пауза"}</button>
              <a class="btn ghost" href="#/live">${l("queue")} Очередь</a>
            </section>`:""}

      ${h.length?`<section class="section">
              <div class="section-head">
                <div>
                  <h2>Быстрый выбор</h2>
                  <p class="muted">Случайные треки из вашей библиотеки</p>
                </div>
                <button class="text-link" data-action="shuffle-library">Перемешать всё ${l("next")}</button>
              </div>
              ${ot(h,{showCover:!0,rowAction:"play-list-row",rowList:"quick"})}
            </section>`:""}

      ${p.length?`<section class="section">
              <div class="section-head">
                <div>
                  <h2>Недавно слушали</h2>
                  <p class="muted">Продолжите с любого места</p>
                </div>
                <a class="text-link" href="#/stats">История ${l("next")}</a>
              </div>
              ${ot(p,{showCover:!0,rowAction:"play-list-row",rowList:"recent"})}
            </section>`:""}

      <section class="section">
        <div class="section-head">
          <div>
            <h2>Недавно добавленные</h2>
            <p class="muted">Свежие поступления в библиотеке</p>
          </div>
          <a class="text-link" href="#/albums">Все альбомы ${l("next")}</a>
        </div>
        <div class="grid cards">${a.slice(0,8).map(re).join("")}</div>
      </section>

      ${o.length?`<section class="section">
              <div class="section-head">
                <div>
                  <h2>Из YouTube Music</h2>
                  <p class="muted">Внешний источник — помечено меткой <span class="track-badge ytm inline">YT</span></p>
                </div>
                <a class="text-link" href="#/ytm">Открыть YouTube ${l("next")}</a>
              </div>
              ${ot(o.slice(0,6),{showCover:!0,rowAction:"play-ytm-row",rowList:"history"})}
            </section>`:""}

      <section class="section">
        <div class="section-head">
          <div>
            <h2>Любимые артисты</h2>
            <p class="muted">${(v=t.topArtists)!=null&&v[0]?`Чаще всего вы слушаете ${b(t.topArtists[0].name)}`:"Начните слушать — и здесь появятся ваши артисты"}</p>
          </div>
          <a class="text-link" href="#/artists">Все артисты ${l("next")}</a>
        </div>
        <div class="grid cards artists-row">${s.slice(0,8).map(Sa).join("")}</div>
      </section>

      <section class="section home-cta">
        <div class="cta-panel">
          <div>
            <div class="eyebrow">${l("chart")} Ваша статистика</div>
            <h2>${t.plays||0} ${Y(t.plays||0,"прослушивание","прослушивания","прослушиваний")}</h2>
            <p class="muted">Часы, любимые артисты, лайки и дизлайки — на отдельной странице.</p>
          </div>
          <a class="btn glass" href="#/stats">${l("chart")} Открыть статистику</a>
        </div>
      </section>
    </div>`}function Fi(){const e=new Date().getHours();return e<6?"Доброй ночи":e<12?"Доброе утро":e<18?"Добрый день":"Добрый вечер"}async function Ui(e){F();const[t,a]=await Promise.all([Vi(),Ta()]);e===r.renderSeq&&(c("#view").innerHTML=`
    <div class="page live-page">
      ${kt("Live","Персональный поток: избранное, любимые артисты и новые находки",{eyebrow:"Автоматический эфир",actions:`<button class="btn primary" data-action="start-live">${l("radio")} ${r.liveMode?"Перезапустить":"Включить Live"}</button>`})}

      <section class="live-hero">
        <div>
          <div class="eyebrow"><span class="live-dot"></span>${r.liveMode?"Эфир идёт":"Готов к запуску"}</div>
          <h2>${r.liveMode?"Поток подбирает следующий трек":"Очередь, которая слушает вас"}</h2>
          <p class="muted">
            ${a.plays?`Учтено ${a.plays} прослушиваний. Чем больше слушаете, тем точнее подбор.`:"Пока нет истории — начните с избранного и любимых артистов."}
          </p>
          <div class="live-tags">
            <span class="chip">Избранное</span>
            <span class="chip">Любимые артисты</span>
            <span class="chip">Редкие треки</span>
            <span class="chip">Без повторов</span>
          </div>
        </div>
        <div class="live-wave" aria-hidden="true">
          ${Array.from({length:24}).map((s,n)=>`<i style="--i:${n}"></i>`).join("")}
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
          ${t.map((s,n)=>{var i,o,h;return`<article class="mix-card ${(i=s.tracks)!=null&&i.length?"":"empty"}" data-action="play-mix" data-index="${n}" tabindex="0">
                <div class="mix-icon">${l(n===0?"heart":n===1?"album":"radio")}</div>
                <div class="mix-body">
                  <h3>${b(s.title)}</h3>
                  <p>${b(s.subtitle)}</p>
                  <span class="muted">${((o=s.tracks)==null?void 0:o.length)||0} ${Y(((h=s.tracks)==null?void 0:h.length)||0,"трек","трека","треков")}</span>
                </div>
                <span class="mix-play">${l("play")}</span>
              </article>`}).join("")}
        </div>
      </section>

    </div>`)}async function Xi(e){var d,g,v;F();const t=await vs().catch(()=>r.meStats||{});if(e!==r.renderSeq)return;r.meStats=t,S.meStats=t;const a=((t.listenedMs||0)/36e5).toFixed(1),s=Math.round((t.listenedMs||0)/6e4),n=Math.max(1,...(t.byDay||[]).map(f=>f.ms)),i=t.recent||[];r.currentTracks=i;const o=[...t.byDay||[]].slice(-14),h=t.likes||0,p=t.dislikes||0;c("#view").innerHTML=`
    <div class="page stats-page">
      ${kt("Статистика","Только ваш аккаунт: время, артисты, жанры и оценки",{eyebrow:"Личные данные",actions:`<a class="btn glass" href="#/favorites">${l("heart")} Избранное</a>`})}

      <section class="stat-cards">
        <div class="stat-card"><span class="stat-icon">${l("clock")}</span><strong>${a} ч</strong><span>${s} минут музыки</span></div>
        <div class="stat-card"><span class="stat-icon">${l("play")}</span><strong>${t.plays||0}</strong><span>прослушиваний</span></div>
        <div class="stat-card"><span class="stat-icon like">${l("heart")}</span><strong>${h}</strong><span>лайков</span></div>
        <div class="stat-card"><span class="stat-icon dislike">${l("thumbDown")}</span><strong>${p}</strong><span>дизлайков</span></div>
      </section>

      <section class="section stats-grid">
        <div class="stats-panel">
          <div class="section-head"><h2>Последние 14 дней</h2><span class="muted">${a} ч всего</span></div>
          ${o.length?`<div class="day-chart">${o.map(f=>{const $=new Date(`${f.day}T00:00:00`).toLocaleDateString("ru-RU",{day:"2-digit",month:"2-digit"}),x=Math.max(4,Math.round(f.ms/n*100));return`<div class="day-col" title="${$}: ${Math.round(f.ms/6e4)} мин">
                      <span class="day-bar" style="height:${x}%"></span>
                      <span class="day-label">${$}</span>
                    </div>`}).join("")}</div>`:'<div class="empty-inline">Пока нет прослушиваний за две недели.</div>'}
        </div>
        <div class="stats-panel">
          <div class="section-head"><h2>Жанры</h2></div>
          ${(d=t.topGenres)!=null&&d.length?`<div class="genre-list">${t.topGenres.map(f=>{var m;return`<div class="genre-row">
                      <span class="genre-name">${b(f.name)}</span>
                      <span class="genre-bar"><i style="width:${Math.min(100,f.plays/(((m=t.topGenres[0])==null?void 0:m.plays)||1)*100)}%"></i></span>
                      <span class="genre-plays">${f.plays}</span>
                    </div>`}).join("")}</div>`:'<div class="empty-inline">Жанры появятся после прослушиваний.</div>'}
        </div>
      </section>

      <section class="section stats-grid">
        <div class="stats-panel">
          <div class="section-head"><h2>Любимые артисты</h2></div>
          ${(g=t.topArtists)!=null&&g.length?`<div class="rank-list">${t.topArtists.map((f,m)=>`<div class="rank-row">
                      <span class="rank-num">${m+1}</span>
                      <span class="rank-main"><strong>${b(f.name)}</strong><small>${f.plays} ${Y(f.plays,"прослушивание","прослушивания","прослушиваний")}</small></span>
                    </div>`).join("")}</div>`:'<div class="empty-inline">Пока нет данных.</div>'}
        </div>
        <div class="stats-panel">
          <div class="section-head"><h2>Топ треков</h2></div>
          ${(v=t.topTracks)!=null&&v.length?`<div class="rank-list">${t.topTracks.slice(0,10).map((f,m)=>`<div class="rank-row">
                      <span class="rank-num">${m+1}</span>
                      <span class="rank-main"><strong>${b(f.title)}</strong><small>${b(f.artist)}</small></span>
                      <span class="rank-plays">${f.plays} ×</span>
                    </div>`).join("")}</div>`:'<div class="empty-inline">Пока нет данных.</div>'}
        </div>
      </section>

      <section class="section">
        <div class="section-head">
          <div><h2>Недавние треки</h2><p class="muted">Можно продолжить с любого места</p></div>
        </div>
        ${i.length?ot(i,{showCover:!0}):'<div class="empty-inline">История пока пуста.</div>'}
      </section>
    </div>`}async function Wi(e){F();const t=await Us();e===r.renderSeq&&(r.currentTracks=[],c("#view").innerHTML=`
    <div class="page">
      ${kt("Артисты",`${t.length} ${Y(t.length,"артист","артиста","артистов")} в библиотеке`,{actions:`<button class="btn glass" data-action="shuffle-library">${l("shuffle")} Перемешать всё</button>`,eyebrow:"Коллекция"})}
      <div class="grid cards">${t.map(Sa).join("")}</div>
    </div>`)}async function Gi(e,t){F();const a=await us(t);if(e!==r.renderSeq)return;const s=a.artist,n=s.album||[];r.currentTracks=[],c("#view").innerHTML=`
    <div class="page">
      <a class="back-link" href="#/artists">${l("back")} Все артисты</a>
      <section class="collection-head">
        <div class="collection-art round">${Bs(s,{size:600,alt:s.name})}</div>
        <div class="collection-info">
          <div class="eyebrow">Артист</div>
          <h1>${b(s.name)}</h1>
          <p class="muted">${n.length} ${Y(n.length,"альбом","альбома","альбомов")}</p>
          <div class="hero-actions">
            <button class="btn primary" data-action="play-artist" data-id="${s.id}">${l("play")} Слушать</button>
            <button class="btn glass" data-action="shuffle-artist" data-id="${s.id}">${l("shuffle")} Перемешать</button>
          </div>
        </div>
      </section>
      <section class="section">
        <div class="section-head"><h2>Альбомы</h2></div>
        <div class="grid cards">${n.map(re).join("")}</div>
      </section>
    </div>`}async function Ji(e){F();const t=await Yi();e===r.renderSeq&&(r.currentTracks=[],c("#view").innerHTML=`
    <div class="page">
      ${kt("Альбомы",`${t.length} ${Y(t.length,"альбом","альбома","альбомов")}`,{eyebrow:"Коллекция"})}
      <div class="grid cards">${t.map(re).join("")}</div>
    </div>`)}async function Qi(e,t){F();const a=await ma(t);if(e!==r.renderSeq)return;const s=a.album,n=s.song||[];r.currentTracks=n,c("#view").innerHTML=`
    <div class="page">
      <a class="back-link" href="#/albums">${l("back")} Все альбомы</a>
      <section class="collection-head album-head">
        <div class="collection-art">${vt(s.coverArt||s.id,{size:800,alt:s.name})}</div>
        <div class="collection-info">
          <div class="eyebrow">${s.year?`Альбом · ${s.year}`:"Альбом"}</div>
          <h1>${b(s.name)}</h1>
          <p class="muted">
            <a class="inline-link" href="#/artist/${s.artistId}">${b(s.artist)}</a>
            · ${n.length} ${Y(n.length,"трек","трека","треков")}
            · ${Hs(s.duration*1e3||0)}
          </p>
          <div class="hero-actions">
            <button class="btn primary" data-action="play-all">${l("play")} Слушать</button>
            <button class="btn glass" data-action="shuffle-all">${l("shuffle")} Перемешать</button>
          </div>
        </div>
      </section>
      <section class="section">
        ${ot(n,{showAlbum:!1})}
      </section>
    </div>`}async function Ki(e){F();const t=await Ea();e===r.renderSeq&&(r.currentTracks=t,c("#view").innerHTML=`
    <div class="page">
      ${kt("Треки",`${t.length} ${Y(t.length,"трек","трека","треков")}`,{eyebrow:"Библиотека",actions:`<button class="btn primary" data-action="play-all">${l("play")} Слушать</button>
                  <button class="btn glass" data-action="shuffle-all">${l("shuffle")} Перемешать</button>`})}
      ${ot(t,{showCover:!0})}
    </div>`)}async function Zi(e){F();const t=await va();e===r.renderSeq&&(S.playlists=t,r.currentTracks=[],c("#view").innerHTML=`
    <div class="page">
      ${kt("Плейлисты",`${t.length} ${Y(t.length,"плейлист","плейлиста","плейлистов")}`,{eyebrow:"Моя музыка",actions:`<button class="btn primary" data-action="new-playlist">${l("add")} Новый плейлист</button>`})}
      ${t.length?`<div class="grid cards">${t.map(tr).join("")}</div>`:`<div class="empty-state"><span class="empty-icon">${l("playlist")}</span><h2>Плейлистов пока нет</h2><p>Соберите подборку из любимых треков.</p><button class="btn primary" data-action="new-playlist">${l("add")} Создать</button></div>`}
    </div>`)}function tr(e){return`<article class="card" data-action="open" data-href="#/playlist/${e.id}" tabindex="0">
    <div class="card-cover">${vt(e.coverArt||e.id,{alt:e.name})}</div>
    <div class="card-body">
      <div class="card-title">${b(e.name)}</div>
      <div class="card-sub">${e.songCount??0} ${Y(e.songCount??0,"трек","трека","треков")}</div>
    </div>
    <button class="card-play" data-action="open" data-href="#/playlist/${e.id}">${l("play")}</button>
  </article>`}async function er(e,t){F();const a=await $n(t);if(e!==r.renderSeq)return;const s=(a.entry||[]).map((n,i)=>({...n,track:i+1}));r.currentTracks=s,c("#view").innerHTML=`
    <div class="page">
      <a class="back-link" href="#/playlists">${l("back")} Все плейлисты</a>
      <section class="collection-head album-head">
        <div class="collection-art">${vt(a.coverArt||a.id,{size:800,alt:a.name})}</div>
        <div class="collection-info">
          <div class="eyebrow">Плейлист</div>
          <h1>${b(a.name)}</h1>
          <p class="muted">${s.length} ${Y(s.length,"трек","трека","треков")} · ${Hs((a.duration||0)*1e3)}</p>
          <div class="hero-actions">
            <button class="btn primary" data-action="play-all">${l("play")} Слушать</button>
            <button class="btn glass" data-action="shuffle-all">${l("shuffle")} Перемешать</button>
            <button class="btn ghost danger" data-action="delete-playlist" data-id="${a.id}">${l("delete")} Удалить</button>
          </div>
        </div>
      </section>
      <section class="section">
        ${ot(s,{showCover:!0,playlistId:a.id})}
      </section>
    </div>`}async function ar(e){F();const[t,a]=await Promise.all([Xs(),r.ytmStatus||se().catch(()=>null)]);if(e!==r.renderSeq)return;const s=t.song||[];r.currentTracks=s,c("#view").innerHTML=`
    <div class="page">
      ${kt("Избранное",`${s.length} ${Y(s.length,"трек","трека","треков")}`,{eyebrow:"Моя музыка",actions:[s.length?`<button class="btn primary" data-action="play-all">${l("play")} Слушать</button>`:"",a!=null&&a.connected?`<button class="btn tonal" data-action="ytm-sync-likes">${l("heartOutline")} Перенести из YouTube</button>`:""].filter(Boolean).join("")})}
      ${s.length?ot(s,{showCover:!0}):`<div class="empty-state"><span class="empty-icon">${l("heartOutline")}</span><h2>Здесь пока пусто</h2><p>Нажимайте на сердечко у трека, чтобы добавить его в избранное.</p></div>`}
      ${(t.album||[]).length?`<section class="section"><div class="section-head"><h2>Любимые альбомы</h2></div>
             <div class="grid cards">${t.album.map(re).join("")}</div></section>`:""}
    </div>`}const La="rustream.searches";function Ws(){try{const e=JSON.parse(localStorage.getItem(La));return Array.isArray(e)?e.slice(0,8):[]}catch{return[]}}function Gs(e){const t=String(e||"").trim();if(t.length<2)return;const a=[t,...Ws().filter(s=>s!==t)].slice(0,8);localStorage.setItem(La,JSON.stringify(a))}function ua(e){const t=String(e||"").trim();if(!t)return;Gs(t);const a=`#/search?q=${encodeURIComponent(t)}`;location.hash===a?q():location.hash=a}async function sr(e,t){const a=c("#search-input");if(a.value!==t&&(a.value=t),!t.trim()){const i=Ws();c("#view").innerHTML=`
      <div class="page search-page">
        <header class="page-head">
          <div>
            <span class="eyebrow">Поиск</span>
            <h1>Что найти?</h1>
          </div>
        </header>

        <form id="page-search-form" class="search-row">
          <label class="searchbox">
            ${l("search")}
            <input id="page-search-input" type="search" placeholder="Треки, альбомы, артисты…" enterkeyhint="search" autocomplete="off" />
          </label>
          <button class="btn primary" type="submit">${l("search")} Искать</button>
        </form>

        ${i.length?`<section class="section">
                <div class="section-head"><h2>Недавние запросы</h2><button class="text-link" data-action="clear-searches">Очистить</button></div>
                <div class="chip-row">${i.map(p=>`<button class="chip-btn" data-action="run-search" data-query="${b(p)}">${b(p)}</button>`).join("")}</div>
              </section>`:""}

        <section class="section">
          <div class="section-head"><h2>Популярное</h2></div>
          <div class="chip-row">
            ${["Chiki The Maid","Intro","Poezd","FLAC","Аниме","Рок","Джаз"].map(p=>`<button class="chip-btn" data-action="run-search" data-query="${b(p)}">${b(p)}</button>`).join("")}
          </div>
        </section>
      </div>`;const o=c("#page-search-form"),h=c("#page-search-input");o==null||o.addEventListener("submit",p=>{p.preventDefault(),ua(h.value)}),h==null||h.addEventListener("keydown",p=>{p.key==="Enter"&&ua(h.value)});return}F();const s=await wn(t);if(e!==r.renderSeq)return;const n=s.song||[];r.currentTracks=n,c("#view").innerHTML=`
    <div class="page">
      ${kt(`Поиск: ${t}`,`Найдено ${n.length} ${Y(n.length,"трек","трека","треков")}, ${(s.album||[]).length} ${Y((s.album||[]).length,"альбом","альбома","альбомов")}`,{eyebrow:"Результаты"})}
      ${(s.artist||[]).length?`<section class="section"><div class="section-head"><h2>Артисты</h2></div><div class="grid cards">${s.artist.map(Sa).join("")}</div></section>`:""}
      ${(s.album||[]).length?`<section class="section"><div class="section-head"><h2>Альбомы</h2></div><div class="grid cards">${s.album.map(re).join("")}</div></section>`:""}
      ${n.length?`<section class="section"><div class="section-head"><h2>Треки</h2></div>${ot(n,{showCover:!0})}</section>`:""}
      ${!n.length&&!(s.album||[]).length&&!(s.artist||[]).length?`<div class="empty-state"><span class="empty-icon">${l("search")}</span><h2>Ничего не найдено</h2><p>Попробуйте другой запрос.</p></div>`:""}
    </div>`}async function nr(e){const a=(await ma(e)).album.song||[];if(!a.length)return w("В альбоме нет треков","warn");r.currentTracks=a,await u.playTracks(a,0)}async function ss(e,t=!1){w("Загружаю альбомы…");const s=(await us(e)).artist.album||[],i=(await Promise.all(s.map(o=>ma(o.id)))).flatMap(o=>o.album.song||[]);if(!i.length)return w("У артиста нет треков","warn");r.currentTracks=i,await u.playTracks(i,0,{shuffle:t})}async function Js(e,t){try{await An(e,t),t===1?(r.favorites.add(e),r.dislikes.delete(e)):t===-1?(r.favorites.delete(e),r.dislikes.add(e)):(r.favorites.delete(e),r.dislikes.delete(e)),S.favorites=null,S.ratings=null,at(`[data-action="like"][data-id="${e}"]`).forEach(a=>{const s=r.favorites.has(e);a.classList.toggle("active",s),a.innerHTML=l(s?"heart":"heartOutline")}),at(`[data-action="dislike"][data-id="${e}"]`).forEach(a=>{a.classList.toggle("active",r.dislikes.has(e))}),Qs(),location.hash.startsWith("#/favorites")&&q(),location.hash.startsWith("#/stats")&&q()}catch(a){w(a.message,"error")}}async function Le(e){const t=r.favorites.has(e);await Js(e,t?0:1),u.track&&u.track.id===e&&ce(u.track,t?"unlike":"like")}async function ns(e){const t=r.dislikes.has(e);await Js(e,t?0:-1),u.track&&u.track.id===e&&ce(u.track,t?"unlike":"dislike")}function Qs(){const e=u.track,t=c("#pb-like"),a=c("#pb-dislike");if(t){const s=e?r.favorites.has(e.id):!1;t.classList.toggle("active",s),t.innerHTML=l(s?"heart":"heartOutline")}if(a){const s=e?r.dislikes.has(e.id):!1;a.classList.toggle("active",s),a.innerHTML=l(s?"thumbDown":"thumbDownOutline")}}async function ir(e){let t=[];try{t=await va()}catch(a){w(a.message,"error")}qe({title:"Добавить в плейлист",body:`
      ${t.length?`<div class="modal-list">${t.map(a=>`<button class="modal-row" data-modal-action="add" data-playlist="${a.id}">
                  <span class="modal-row-ico">${l("playlist")}</span>
                  <span><strong>${b(a.name)}</strong><small>${a.songCount??0} треков</small></span>
                  ${l("next")}
                </button>`).join("")}</div>`:'<p class="muted">Плейлистов пока нет — создайте первый.</p>'}
      <div class="modal-new">
        <input class="input" id="new-playlist-name" placeholder="Название нового плейлиста" />
        <button class="btn primary" data-modal-action="create" data-track="${e}">${l("add")} Создать</button>
      </div>`,onMount:a=>{a.addEventListener("click",async s=>{const n=s.target.closest("[data-modal-action]");if(n&&(n.dataset.modalAction==="add"&&(await Sn(n.dataset.playlist,e),it(),S.playlists=null,w("Трек добавлен в плейлист")),n.dataset.modalAction==="create")){const o=c("#new-playlist-name",a).value.trim()||"Мой плейлист";await ps(o,[e]),it(),S.playlists=null,w("Плейлист создан"),location.hash.startsWith("#/playlists")&&q()}})}})}async function rr(){qe({title:"Новый плейлист",body:`<input class="input" id="new-playlist-name" placeholder="Например: Вечерний плейлист" autofocus />
           <div class="modal-actions">
             <button class="btn ghost" data-modal-action="cancel">Отмена</button>
             <button class="btn primary" data-modal-action="create">Создать</button>
           </div>`,onMount:e=>{const t=c("#new-playlist-name",e);t.focus(),e.addEventListener("click",async a=>{var n;const s=(n=a.target.closest("[data-modal-action]"))==null?void 0:n.dataset.modalAction;if(s==="cancel"&&it(),s==="create"){const i=t.value.trim();if(!i)return t.focus();await ps(i,[]),it(),S.playlists=null,w("Плейлист создан"),q()}}),t.addEventListener("keydown",a=>{var s;a.key==="Enter"&&((s=c('[data-modal-action="create"]',e))==null||s.click())})}})}function qe({title:e,body:t,onMount:a}){const s=c("#modal-root");s.innerHTML=`
    <div class="modal-backdrop" data-modal-action="close">
      <div class="modal" role="dialog" aria-modal="true">
        <div class="modal-head"><h3>${b(e)}</h3><button class="icon-btn" data-modal-action="close">${l("close")}</button></div>
        <div class="modal-body">${t}</div>
      </div>
    </div>`,document.body.classList.add("modal-open");const n=c(".modal",s);s.querySelector(".modal-backdrop").addEventListener("click",i=>{i.target.dataset.modalAction==="close"&&it()}),a==null||a(n)}function it(){c("#modal-root").innerHTML="",document.body.classList.remove("modal-open")}function or(){qe({title:"Горячие клавиши",body:`<div class="hotkeys">${[["Space","Играть / пауза"],["N","Следующий трек"],["P","Предыдущий трек"],["S","Перемешать"],["R","Повтор: выкл → все → один"],["M","Звук вкл / выкл"],["L","Лайк текущему треку"],["Shift + ← / →","Перемотка на 5 секунд"],["Ctrl + K","Поиск"],["Esc","Закрыть окно / плеер"]].map(([t,a])=>`<div class="hotkey-row"><kbd>${t}</kbd><span>${b(a)}</span></div>`).join("")}</div>`})}function Ot(e="lyrics"){r.npOpen=!0,r.npTab=e;const t=c("#np");t.hidden=!1,requestAnimationFrame(()=>t.classList.add("open")),setTimeout(()=>t.classList.add("open"),80),Rt()}function Me(){r.npOpen=!1;const e=c("#np");e.classList.remove("open"),setTimeout(()=>{r.npOpen||(e.hidden=!0)},260)}function lr(e){r.npTab=e,Rt()}function Rt(){if(!r.npOpen)return;const e=u.track;at(".np-tab").forEach(s=>s.classList.toggle("active",s.dataset.npTab===r.npTab)),c("#np").classList.toggle("compact",r.npTab!=="lyrics");const t=c("#np-side");t.innerHTML=`
    <div class="np-cover">${vt((e==null?void 0:e.coverArt)||(e==null?void 0:e.albumId),{size:900,alt:(e==null?void 0:e.title)||""})}</div>
    <div class="np-meta">
      <div class="eyebrow">${l("wave")} Сейчас играет</div>
      <h2>${b((e==null?void 0:e.title)||"Ничего не играет")}</h2>
      <p class="np-artist">${b((e==null?void 0:e.artist)||"Выберите трек")}</p>
      <p class="muted">${b((e==null?void 0:e.album)||"")}${e!=null&&e.year?` · ${e.year}`:""}</p>
      <div class="np-chips" id="np-chips">
        ${e?`
          ${ka(e)?'<span class="chip ytm-chip" title="Источник: YouTube Music">YouTube</span>':""}
          <span class="chip">${(e.suffix||"flac").toUpperCase()}</span>
          <span class="chip">${e.bitRate?`${e.bitRate} kbps`:"lossless"}</span>
          <span class="chip" id="np-buffer">буфер 0:00</span>
        `:""}
      </div>
      <div class="np-controls">
        <button class="icon-btn ${u.shuffle?"active":""}" data-action="shuffle" title="Перемешать">${l("shuffle")}</button>
        <button class="icon-btn" data-action="prev" title="Предыдущий">${l("prev")}</button>
        <button class="play-btn" data-action="toggle" title="${u.paused?"Играть":"Пауза"}">${l(u.paused?"play":"pause")}</button>
        <button class="icon-btn" data-action="next" title="Следующий">${l("next")}</button>
        <button class="icon-btn ${u.repeat!=="off"?"active":""}" data-action="repeat" title="Повтор">${l(u.repeat==="one"?"repeatOne":"repeat")}</button>
      </div>
      <div class="np-actions">
        <button class="icon-btn like ${e&&r.favorites.has(e.id)?"active":""}" data-action="like-current" title="В избранное">${l(e&&r.favorites.has(e.id)?"heart":"heartOutline")}</button>
        <button class="icon-btn dislike ${e&&r.dislikes.has(e.id)?"active":""}" data-action="dislike-current" title="Не нравится">${l(e&&r.dislikes.has(e.id)?"thumbDown":"thumbDownOutline")}</button>
        <button class="icon-btn" data-action="add-to-playlist" data-id="${(e==null?void 0:e.id)||""}" ${e?"":"disabled"} title="В плейлист">${l("add")}</button>
        <button class="icon-btn" data-action="jump-album" ${e!=null&&e.albumId?"":"disabled"} title="К альбому">${l("album")}</button>
      </div>
    </div>`;const a=c("#np-panel");r.npTab==="lyrics"?Zs(a,e):r.npTab==="eq"?Ie(a):an(a)}function Ks(){r.npOpen&&r.npTab==="queue"&&Rt()}async function Zs(e,t){var n,i;if(!t){e.innerHTML=en("lyrics","Текст появится здесь","Включите трек — и мы поищем файл .lrc рядом с аудио.");return}if(e.innerHTML='<div class="panel-loading"><span class="spinner"></span>Ищу текст…</div>',r.lyricsTrackId!==t.id||r.lyricsRefresh)try{r.lyrics=await On(t.id,r.lyricsRefresh),r.lyricsTrackId=t.id,r.lyricsRefresh=!1,r.lyricsActiveKey=null}catch{r.lyrics=null}if(r.npTab!=="lyrics")return;const a=r.lyrics;if(!a||!a.plain&&!((n=a.synced)!=null&&n.length)){e.innerHTML=`<div class="panel-empty">
      <span class="empty-icon">${l("lyrics")}</span>
      <h3>Текст не найден</h3>
      <p>Локального .lrc/.txt нет, интернет-поиск ничего не вернул. Можно попробовать ещё раз.</p>
      <button class="btn glass" data-action="refresh-lyrics">${l("refresh")} Искать в интернете</button>
    </div>`;return}const s=a.source==="lrclib"?"LRCLIB":a.source==="local"?"локальный файл":a.source==="lyrics.ovh"?"lyrics.ovh":"кэш";e.innerHTML=`
    <div class="panel-title">
      <h3>Текст песни</h3>
      <span class="lyrics-source">${l("wave")} ${b(s)}</span>
      <button class="icon-btn" data-action="refresh-lyrics" title="Найти заново">${l("refresh")}</button>
    </div>
    <div class="lyrics" id="lyrics-body">
      ${(i=a.synced)!=null&&i.length?a.synced.map((o,h)=>`<div class="lyric-line" data-index="${h}" data-time="${o.time_ms}">${b(o.text)}</div>`).join(""):`<div class="lyrics-plain">${b(a.plain).replace(/\n/g,"<br />")}</div>`}
    </div>`,tn()}function tn(){if(r.npTab!=="lyrics")return;const e=at(".lyric-line");if(!e.length)return;const t=u.currentTime*1e3;let a=-1;e.forEach((n,i)=>{Number(n.dataset.time)<=t&&(a=i)}),a<0&&(a=0),e.forEach((n,i)=>n.classList.toggle("active",i===a));const s=`${r.lyricsTrackId||""}:${a}`;a>=0&&r.lyricsActiveKey!==s&&(r.lyricsActiveKey=s,e[a].scrollIntoView({block:"center",behavior:"smooth"}))}function en(e,t,a){return`<div class="panel-empty"><span class="empty-icon">${l(e)}</span><h3>${b(t)}</h3><p>${b(a)}</p></div>`}function Ie(e){const t=u.eqState;e.innerHTML=`
    <div class="panel-title">
      <h3>Эквалайзер</h3>
      <label class="switch">
        <input type="checkbox" id="eq-enabled" ${t.enabled?"checked":""} />
        <span></span>
      </label>
    </div>
    <div class="eq-presets">
      ${Object.entries(ca).map(([a,s])=>`<button class="chip-btn ${t.preset===a?"active":""}" data-eq-preset="${a}">${b(s.name)}</button>`).join("")}
      <button class="chip-btn ${t.preset==="custom"?"active":""}" disabled>Своя</button>
    </div>
    <div class="eq ${t.enabled?"":"disabled"}">
      ${Os.map((a,s)=>{const n=Number(t.gains[s])||0,i=(12-n)/24*100;return`
        <div class="eq-band">
          <span class="eq-value" id="eq-val-${s}">${n>0?"+":""}${n}</span>
          <div class="eq-track" data-eq-band="${s}" role="slider" tabindex="0"
               aria-label="${a>=1e3?`${a/1e3} кГц`:`${a} Гц`}"
               aria-valuemin="-12" aria-valuemax="12" aria-valuenow="${n}">
            <span class="eq-center"></span>
            <span class="eq-fill" style="top:${Math.min(i,50)}%;height:${Math.abs(50-i)}%"></span>
            <span class="eq-thumb" style="top:${i}%"></span>
          </div>
          <span class="eq-freq">${a>=1e3?`${a/1e3}k`:a}</span>
        </div>`}).join("")}
    </div>
    <div class="eq-foot">
      <span class="muted">10 полос · ±12 дБ</span>
      <button class="btn ghost" data-action="reset-eq">${l("refresh")} Сбросить</button>
    </div>`}function an(e){const t=u.queue,a=Rs(t.length,u.index),s=r.liveMode?`<h3>Поток · осталось ${a}</h3>`:`<h3>Очередь</h3><span class="muted">${t.length} ${Y(t.length,"трек","трека","треков")}</span>`;e.innerHTML=`
    <div class="panel-title">${s}</div>
    ${t.length?`<div class="queue-list" id="queue-list">${t.map((i,o)=>`
              <button class="queue-row ${o===u.index?"active":""}" data-action="play-queue" data-index="${o}" data-track-id="${i.id}">
                <span class="queue-drag-handle">${l("menu")}</span>
                <span class="queue-cover">${vt(i.coverArt||i.albumId,{size:80})}</span>
                <span class="queue-main"><strong>${b(i.title)}</strong><small>${b(i.artist||"")}</small></span>
                ${js(i)}
                <span class="queue-time">${ut(i.duration)}</span>
              </button>`).join("")}</div>`:en("queue","Очередь пуста","Нажмите на трек или альбом, чтобы начать воспроизведение.")}`;const n=c("#queue-list");n&&t.length>0&&new T(n,{animation:150,handle:".queue-drag-handle",ghostClass:"queue-row-ghost",dragClass:"queue-row-drag",onEnd:i=>{i.oldIndex!==i.newIndex&&(u.moveInQueue(i.oldIndex,i.newIndex),setTimeout(()=>an(e),50))}})}function Ma(){const e=u.track,t=c("#pb-title"),a=c("#pb-artist"),s=c("#pb-cover-img"),n=c("#quality-format"),i=c("#quality-detail");if(!e){t.textContent="Ничего не играет",a.textContent="Выберите трек",c(".pb-cover").classList.remove("loaded"),n.textContent="—",i.textContent="",is(null);return}t.textContent=e.title||"",a.textContent=[e.artist,e.album].filter(Boolean).join(" · "),a.title="",a.classList.remove("pb-error"),e.coverArt||e.albumId?(s.src=$t(e.coverArt||e.albumId,160),s.onload=()=>c(".pb-cover").classList.add("loaded")):(s.removeAttribute("src"),c(".pb-cover").classList.remove("loaded")),n.textContent=(e.suffix||"flac").toUpperCase();const o=c("#pb-source");o&&(o.hidden=!ka(e)),i.textContent=[e.bitRate?`${e.bitRate} kbps`:null,e.size?Te(e.size):null].filter(Boolean).join(" · "),Qs(),is(e)}function is(e){if("mediaSession"in navigator){if(!e){navigator.mediaSession.metadata=null;return}navigator.mediaSession.metadata=new MediaMetadata({title:e.title||"Без названия",artist:e.artist||"Неизвестный артист",album:e.album||"",artwork:[{src:$t(e.coverArt||e.albumId,96),sizes:"96x96",type:"image/jpeg"},{src:$t(e.coverArt||e.albumId,128),sizes:"128x128",type:"image/jpeg"},{src:$t(e.coverArt||e.albumId,256),sizes:"256x256",type:"image/jpeg"},{src:$t(e.coverArt||e.albumId,512),sizes:"512x512",type:"image/jpeg"}]})}}"mediaSession"in navigator&&(navigator.mediaSession.setActionHandler("play",()=>u.play()),navigator.mediaSession.setActionHandler("pause",()=>u.pause()),navigator.mediaSession.setActionHandler("previoustrack",()=>u.prev()),navigator.mediaSession.setActionHandler("nexttrack",()=>u.next()),navigator.mediaSession.setActionHandler("seekto",e=>{e.seekTime!==void 0&&u.seekTo(e.seekTime)}),navigator.mediaSession.setActionHandler("seekbackward",e=>{u.seekBy(-(e.seekOffset||10))}),navigator.mediaSession.setActionHandler("seekforward",e=>{u.seekBy(e.seekOffset||10)}));function At(){const e=u.duration,t=u.currentTime,a=e?t/e*100:0;c("#cur-time").textContent=ut(t),c("#total-time").textContent=ut(e),c("#seek").value=String(a),c("#seek-fill").style.width=`${a}%`;const s=c("#np-seek");s&&(s.value=String(a),c("#np-seek-fill").style.width=`${a}%`,c("#np-cur-time").textContent=ut(t),c("#np-total-time").textContent=ut(e)),sn(),tn()}function sn(){const e=u.buffered;c("#seek-buffer").style.width=`${e.percent}%`;const t=c("#np-seek-buffer");t&&(t.style.width=`${e.percent}%`);const a=c("#np-buffer");a&&(a.textContent=`буфер ${ut(e.ahead)}`,a.title=`Загружено ${Te(u.estimatedBufferedBytes())}`);const s=c("#quality-detail");s&&u.track&&(s.textContent=[u.track.bitRate?`${u.track.bitRate} kbps`:null,u.track.size?Te(u.track.size):null,`буфер ${ut(e.ahead)}`].filter(Boolean).join(" · "))}function oe(){var s;const e=!u.paused&&!!u.track;c("#play-btn").innerHTML=l(e?"pause":"play"),c("#pb-cover").classList.toggle("playing",e);const t=c('.np-controls [data-action="toggle"]');t&&(t.innerHTML=l(e?"pause":"play"),t.title=e?"Пауза":"Играть");const a=((s=u.track)==null?void 0:s.id)||null;at(".track-row").forEach(n=>{n.classList.toggle("playing",!!a&&n.dataset.trackId===a)})}function _a(){c("#shuffle-btn").classList.toggle("active",u.shuffle),c("#repeat-btn").classList.toggle("active",u.repeat!=="off"),c("#repeat-btn").innerHTML=l(u.repeat==="one"?"repeatOne":"repeat");const e=c('.np-controls [data-action="shuffle"]');e&&e.classList.toggle("active",u.shuffle);const t=c('.np-controls [data-action="repeat"]');t&&(t.classList.toggle("active",u.repeat!=="off"),t.innerHTML=l(u.repeat==="one"?"repeatOne":"repeat"))}function le(){c("#volume").value=String(u.volumePercent);const e=u.volumePercent===0?"volumeOff":u.volumePercent<50?"volumeDown":"volumeUp";c("#volume-btn").innerHTML=l(e);const t=c("#np-volume");if(t){t.value=String(u.volumePercent);const a=c("#np-volume-icon");a&&(a.innerHTML=l(e))}}function nn(){var t,a;const e=(a=(t=r.ytmStatus)==null?void 0:t.account)==null?void 0:a.photo;return typeof e=="string"&&e.startsWith("http")?e:""}function cr(e,t="user-avatar"){const a=nn();return a?`<span class="${t} has-photo"><img src="${b(a)}" alt="" referrerpolicy="no-referrer" /></span>`:`<span class="${t}">${b($a(e))}</span>`}function rn(){const e=ee(),t=c("#user-avatar"),a=c("#user-name"),s=nn();t&&(s?(t.classList.add("has-photo"),t.innerHTML=`<img src="${b(s)}" alt="" referrerpolicy="no-referrer" />`):(t.classList.remove("has-photo"),t.textContent=$a(e))),a&&(a.textContent=e)}function on(e){const t=c("#auth-screen");t&&(t.hidden=!1,document.body.classList.add("auth-locked"),c("#auth-login-view").hidden=e!=="login",c("#auth-register-view").hidden=e!=="register",setTimeout(()=>{var a;return(a=c(e==="login"?"#login-username":"#register-invite"))==null?void 0:a.focus()},60))}function xt(){on("login")}async function xa(e=""){on("register");const t=c("#register-invite"),a=c("#register-invite-hint");if(t.value=e.trim(),!e.trim()){a.textContent="Вставьте код приглашения от администратора.";return}a.textContent="Проверяю приглашение…";try{const s=await Xn(e.trim());a.innerHTML=`Приглашение от <strong>${b(s.invitedBy)}</strong>${s.isAdmin?" · администратор":""}`}catch(s){a.textContent=s.message||"Приглашение недействительно"}}function dr(){const e=c("#auth-screen");e&&(e.hidden=!0,document.body.classList.remove("auth-locked"))}async function Aa(){var e;try{r.authConfig=await sa();const t=await Mn();if(!t.user){xt(),location.hash.startsWith("#/register")&&q();return}r.me=t.user,r.meSettings=t.settings,He(((e=t.settings)==null?void 0:e.theme)||localStorage.getItem("rustream.theme")||"violet"),r.ytmStatus=await se().catch(()=>null),rn(),dr(),await Promise.all([Xs(),Ta()]),hr(),await Pa(),q()}catch(t){Vs(t)||console.error(t),xt()}}function Z(e){r.liveMode=!!e,e||(r.liveSessionId=null),u.setLiveMode(!!e)}const ln="rustream.playerSyncedAt";let rs=null;function ur(){return Number(localStorage.getItem(ln))||0}function cn(e){Number(e)>0&&localStorage.setItem(ln,String(e))}function Oe(){!r.me||!u.queue.length||r.skipPushUntil&&Date.now()<r.skipPushUntil||(clearTimeout(rs),rs=setTimeout(async()=>{try{const e=await ti(u.snapshotState());cn(e==null?void 0:e.updatedAt)}catch{}},3e3))}async function Pa({force:e=!1}={}){var h,p;let t;try{t=await Zn()}catch{return}const a=Number(t==null?void 0:t.updatedAt)||0,s=t==null?void 0:t.state;if(!((h=s==null?void 0:s.queue)!=null&&h.length)||!e&&a<=ur())return;const n=s.queue[Math.min(Number(s.index)||0,s.queue.length-1)],i=(n==null?void 0:n.id)&&n.id===((p=u.track)==null?void 0:p.id);if(!e&&!u.paused&&!i)return;const o=u.applyRemote(s);o&&(cn(a),r.skipPushUntil=Date.now()+5e3,r.liveMode=!!o.liveMode,Ma(),oe(),At(),location.hash.startsWith("#/live")&&q())}setInterval(()=>{document.hidden||Pa()},3e4);document.addEventListener("visibilitychange",()=>{document.hidden||Pa()});u.addEventListener("track",Oe);u.addEventListener("queue",Oe);u.addEventListener("state",Oe);window.addEventListener("pagehide",()=>{if(!(!r.me||!u.queue.length))try{fetch("/api/me/player",{method:"PUT",headers:{"content-type":"application/json"},body:JSON.stringify({state:u.snapshotState()}),keepalive:!0}).catch(()=>{})}catch{}});function hr(){const e=u.restore();e&&(r.liveMode=!!e.liveMode,Ma(),oe(),_a(),At())}const Ca=new xi({fetchNext:e=>gs(r.liveSessionId,e),getQueue:()=>u.queue,append:e=>{u.appendTracks(e),Oe(),Ks()}});function pr(){!r.liveMode||!r.liveSessionId||Ca.onTrackChange(u.index).catch(()=>{})}u.addEventListener("track",pr);async function fr(){try{w("Собираю персональный поток…");const e=u.queue[u.index],t=await zn(void 0,Ns.batch,e?{type:"track",id:e.id}:null);if(!t.tracks.length)return w("В библиотеке пока нет треков","warn");Z(!0),r.liveSessionId=t.sessionId,Ca.reset(),r.currentTracks=t.tracks,await u.playTracks(t.tracks,0),w("Live включён"),location.hash.startsWith("#/live")&&q()}catch(e){if(pt(e))return;w(e.message,"error")}}async function mr(e){var a;const t=r.liveMixes[e];if(!((a=t==null?void 0:t.tracks)!=null&&a.length))return w("В этом миксе пока нет треков","warn");Z(!1),r.currentTracks=t.tracks,await u.playTracks(t.tracks,0),w(`Играет: ${t.title}`)}const Da=[{id:"violet",name:"Фиолетовая"},{id:"ocean",name:"Океан"},{id:"sunset",name:"Закат"},{id:"forest",name:"Лес"},{id:"mono",name:"Моно"}],_e=/^#[0-9a-f]{6}$/i;function ha(e){const t=e.replace("#","");return{r:parseInt(t.slice(0,2),16),g:parseInt(t.slice(2,4),16),b:parseInt(t.slice(4,6),16)}}function vr({r:e,g:t,b:a}){const s=n=>Math.max(0,Math.min(255,Math.round(n)));return`#${[s(e),s(t),s(a)].map(n=>n.toString(16).padStart(2,"0")).join("")}`}function Dt(e,t,a){const s=ha(e),n=ha(t);return vr({r:s.r*a+n.r*(1-a),g:s.g*a+n.g*(1-a),b:s.b*a+n.b*(1-a)})}function gr(e){const{r:t,g:a,b:s}=ha(e),n=i=>{const o=i/255;return o<=.03928?o/12.92:((o+.055)/1.055)**2.4};return .2126*n(t)+.7152*n(a)+.0722*n(s)}function os(e){return gr(e)>.42?"#1a1917":"#ffffff"}function dn(e){const t=document.documentElement.classList.contains("light-mode"),a=t?"#faf8f4":"#101013",s=t?"#efece4":"#17171c",n=t?.06:.1,i=Dt(e,a,n),o=Dt(e,s,n*1.25),h=Dt(e,t?"#e9e5dc":"#1d1d23",n*1.4),p=Dt(e,t?"#ffffff":"#101013",t?.22:.3),d=document.body.style;d.setProperty("--primary",e),d.setProperty("--on-primary",os(e)),d.setProperty("--primary-container",p),d.setProperty("--on-primary-container",os(p)),d.setProperty("--surface",i),d.setProperty("--surface-container",o),d.setProperty("--surface-container-high",h),d.setProperty("--surface-container-highest",Dt(e,h,.5)),d.setProperty("--surface-container-low",Dt(e,i,.5))}function br(){const e=document.body.style;["--primary","--on-primary","--primary-container","--on-primary-container","--surface","--surface-container","--surface-container-high","--surface-container-highest","--surface-container-low"].forEach(t=>e.removeProperty(t))}function He(e){const t=Da.some(s=>s.id===e),a=t?e:_e.test(e||"")?e.toLowerCase():"violet";r.theme=a,document.body.dataset.theme=t?a:"custom",localStorage.setItem("rustream.theme",a),t?br():dn(a)}function pa(e){const t=e==="auto"?window.matchMedia("(prefers-color-scheme: light)").matches?"light":"dark":e;document.documentElement.classList.toggle("light-mode",t==="light"),r.theme&&_e.test(r.theme)&&dn(r.theme)}(function(){const t=localStorage.getItem("colorMode")||"dark";pa(t),window.matchMedia("(prefers-color-scheme: light)").addEventListener("change",()=>{localStorage.getItem("colorMode")==="auto"&&pa("auto")})})();const un=[{id:"compact",name:"Компактно"},{id:"default",name:"Обычно"},{id:"large",name:"Крупно"}];function hn(e){const t=un.some(a=>a.id===e)?e:"default";r.density=t,document.documentElement.dataset.density=t,localStorage.setItem("rustream.density",t)}(function(){hn(localStorage.getItem("rustream.density")||"default")})();async function pn(e){He(e);try{await ms({theme:r.theme}),r.meSettings={...r.meSettings||{},theme:r.theme}}catch(t){w(t.message,"error")}}function yr(e){var n,i,o,h,p,d,g,v;const t=r.meSettings||{},a=(n=r.authConfig)==null?void 0:n.lastfm,s=r.lastfmConfig||{};return`
    <div class="settings-sections">
      <section class="settings-section">
        <h4>${l("person")} Профиль</h4>
        <form id="settings-profile-form" class="settings-form">
          <label class="field"><span>Отображаемое имя</span>
            <input class="input" id="settings-display-name" value="${b(((i=r.me)==null?void 0:i.displayName)||"")}" />
          </label>
          <button class="btn tonal" type="submit">Сохранить имя</button>
        </form>
        <div class="settings-meta">
          <span>Логин: <strong>${b(((o=r.me)==null?void 0:o.username)||"")}</strong></span>
          ${(h=r.me)!=null&&h.isAdmin?'<span class="chip">администратор</span>':""}
        </div>
      </section>

      <section class="settings-section">
        <h4>${l("palette")} Оформление</h4>
        <p class="muted small">Цветовая тема сохраняется в аккаунте и применяется на всех устройствах.</p>
        <div class="theme-picker">
          ${Da.map(f=>`<button class="theme-swatch ${r.theme===f.id?"active":""}" data-theme-choice="${f.id}" title="${f.name}">
              <span class="swatch-dot theme-${f.id}"></span><span>${f.name}</span>
            </button>`).join("")}
        </div>
      </section>

      <section class="settings-section">
        <h4>${l("radio")} Скробблинг</h4>
        <p class="muted small">История и статистика пишутся локально всегда. Внешние сервисы получают прослушивания только после подключения.</p>
        <div class="settings-sub">
          <h5>Что отправлять</h5>
          <label class="switch">
            <input type="checkbox" id="settings-scrobble-enabled" ${t.scrobbleEnabled===!1?"":"checked"} />
            <span>Отправлять прослушивания в Last.fm и ListenBrainz</span>
          </label>
          <label class="switch">
            <input type="checkbox" id="settings-scrobble-ytm" ${t.scrobbleYtm===!1?"":"checked"} ${t.scrobbleEnabled===!1?"disabled":""} />
            <span>Включая треки, которые играют с YouTube</span>
          </label>
          <p class="muted small">Локальная история и статистика ведутся всегда; эти галочки влияют только на внешние сервисы.</p>
          <button class="btn tonal" data-settings-action="save-scrobble-prefs">${l("check")} Сохранить настройки скробблинга</button>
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
            <span class="status-dot ${t.listenbrainzConnected?"on":""}"></span>
            ListenBrainz: ${t.listenbrainzConnected?`подключён${t.listenbrainzUsername?` как ${b(t.listenbrainzUsername)}`:""}`:"не подключён"}
          </div>
          <p class="muted small">После подключения в «Плейлистах» появятся подборки ListenBrainz (Daily Jams, Weekly Jams, Weekly Exploration, «Непрослушанный микс»), которые сервер обновляет сам.</p>
          <div class="settings-inline">
            <button class="btn primary" data-settings-action="save-scrobbling" data-scope="listenbrainz">${l("check")} Сохранить токен</button>
            <button class="btn ghost" data-settings-action="lb-disconnect" ${t.listenbrainzConnected?"":"disabled"}>Отключить</button>
          </div>
        </div>

        <div class="settings-sub">
          <h5>Last.fm</h5>
          <p class="muted small">Тоже бесплатно, но серверу нужны ключи приложения — их создаёт администратор один раз.</p>
        <div class="settings-status">
          <span class="status-dot ${t.lastfmConnected?"on":""}"></span>
          Last.fm: ${t.lastfmConnected?`подключён${t.lastfmUsername?` как ${b(t.lastfmUsername)}`:""}`:"не подключён"}
        </div>
        <div class="settings-inline">
          <button class="btn glass" data-settings-action="lastfm-connect" ${a?"":"disabled"}>${l("wave")} Подключить Last.fm</button>
          <button class="btn ghost" data-settings-action="lastfm-complete" ${t.lastfmConnected?"disabled":""}>Завершить</button>
        </div>
        ${a?"":'<p class="muted small">Для авторизации Last.fm нужны ключи приложения ниже (или в config.toml).</p>'}
        ${(p=r.me)!=null&&p.isAdmin?`
          <div class="settings-sub">
            <h5>Ключи приложения Last.fm</h5>
            <p class="muted small">Создайте приложение на last.fm/api/account/create. Ключи пишутся в config.toml и применяются сразу.</p>
            <label class="field"><span>API key</span>
              <input class="input" id="settings-lastfm-api-key" name="lastfm-api-key" autocomplete="off" autocapitalize="none" spellcheck="false" data-lpignore="true" value="${b(s.apiKey||"")}" placeholder="32 символа" />
            </label>
            <label class="field"><span>API secret</span>
              <input class="input" id="settings-lastfm-api-secret" name="lastfm-api-secret" type="password" autocomplete="new-password" data-lpignore="true" placeholder="${s.apiSecretSet?"секрет уже сохранён — оставьте пустым":"секрет приложения"}" />
            </label>
            <div class="settings-inline">
              <button class="btn tonal" data-settings-action="save-lastfm-app">Сохранить ключи приложения</button>
              <button class="btn ghost danger" data-settings-action="clear-lastfm-app">Удалить ключи</button>
            </div>
          </div>`:""}
        <label class="field"><span>Last.fm session key (вручную)</span>
          <input class="input" id="settings-lastfm-key" name="lastfm-session-key" autocomplete="off" spellcheck="false" data-lpignore="true" placeholder="оставьте пустым, чтобы не менять" />
        </label>
        <button class="btn tonal" data-settings-action="save-scrobbling" data-scope="lastfm">Сохранить Last.fm</button>
        </div>
      </section>

      <section class="settings-section">
        <h4>${l("settings")} Безопасность</h4>
        <form id="settings-password-form" class="settings-form">
          <label class="field"><span>Текущий пароль</span>
            <span class="input-wrap">
              <input class="input" id="settings-current-password" type="password" autocomplete="current-password" />
              <button class="reveal-btn" type="button" data-action="toggle-password" data-target="settings-current-password" aria-label="Показать пароль">${l("eye")}</button>
            </span>
          </label>
          <label class="field"><span>Новый пароль</span>
            <span class="input-wrap">
              <input class="input" id="settings-new-password" type="password" autocomplete="new-password" />
              <button class="reveal-btn" type="button" data-action="toggle-password" data-target="settings-new-password" aria-label="Показать пароль">${l("eye")}</button>
            </span>
          </label>
          <button class="btn tonal" type="submit">Сменить пароль</button>
        </form>
      </section>

      <section class="settings-section">
        <h4>${l("library")} Библиотека</h4>
        <p class="muted small">Сканер перечитывает папки каждые ${((d=r.authConfig)==null?void 0:d.scanInterval)||300} секунд. Новые файлы появятся автоматически.</p>
        <div class="settings-inline">
          <button class="btn glass" data-settings-action="rescan">${l("refresh")} Пересканировать сейчас</button>
          <button class="btn ghost danger" data-settings-action="clear-history">${l("delete")} Очистить историю</button>
        </div>
      </section>

      ${(g=r.me)!=null&&g.isAdmin?`
      <section class="settings-section">
        <h4>${l("person")} Пользователи</h4>
        <p class="muted small">Новый человек может войти двумя способами: вы создаёте ему логин и пароль здесь, либо выдаёте код приглашения — блок «Приглашения» на странице профиля.</p>
        <div class="user-list" id="settings-user-list">
          ${(e||[]).map(f=>{var m;return`
            <div class="user-row">
              <span class="user-avatar small">${b($a(f.displayName||f.username))}</span>
              <span class="user-row-main"><strong>${b(f.displayName||f.username)}</strong><small>@${b(f.username)}${f.isAdmin?" · админ":""}</small></span>
              ${f.id===((m=r.me)==null?void 0:m.id)?'<span class="chip">вы</span>':`<button class="icon-btn" data-settings-action="delete-user" data-id="${f.id}" title="Удалить">${l("delete")}</button>`}
            </div>`}).join("")}
        </div>
        <div class="settings-form user-create">
          <label class="field"><span>Логин</span><input class="input" id="new-user-name" autocapitalize="none" /></label>
          <label class="field"><span>Пароль</span>
            <span class="input-wrap">
              <input class="input" id="new-user-password" type="password" autocomplete="new-password" />
              <button class="reveal-btn" type="button" data-action="toggle-password" data-target="new-user-password" aria-label="Показать пароль">${l("eye")}</button>
            </span>
          </label>
          <label class="field"><span>Имя</span><input class="input" id="new-user-display" /></label>
          <label class="checkline"><input type="checkbox" id="new-user-admin" /> Администратор</label>
          <button class="btn tonal" data-settings-action="create-user">Добавить пользователя</button>
        </div>
      </section>`:""}

      <section class="settings-section">
        <h4>${l("logout")} Сеанс</h4>
        <p class="muted small">Вход действует 90 дней и продлевается автоматически, пока вы пользуетесь сайтом. Subsonic API: логин <code>${b(((v=r.me)==null?void 0:v.username)||"")}</code>, пароль — ваш пароль. Ключ API: <code>${b(t.subsonicApiKey||"—")}</code></p>
        <button class="btn ghost danger" data-settings-action="logout">${l("logout")} Выйти из аккаунта</button>
      </section>
    </div>`}async function qt(){if(!r.me)return xt();let e=[];if(r.me.isAdmin)try{[e,r.lastfmConfig]=await Promise.all([Hn(),Ye().catch(()=>({}))])}catch(t){pt(t)}qe({title:"Аккаунт и настройки",body:yr(e),onMount:t=>{var a,s,n;(a=c("#settings-profile-form",t))==null||a.addEventListener("submit",async i=>{i.preventDefault();try{await Ia(c("#settings-display-name",t).value.trim()),r.me.displayName=c("#settings-display-name",t).value.trim(),rn(),w("Имя обновлено")}catch(o){w(o.message,"error")}}),(s=c("#settings-scrobble-enabled",t))==null||s.addEventListener("change",i=>{const o=c("#settings-scrobble-ytm",t);o&&(o.disabled=!i.target.checked)}),(n=c("#settings-password-form",t))==null||n.addEventListener("submit",async i=>{i.preventDefault();try{await Pn(c("#settings-current-password",t).value,c("#settings-new-password",t).value),c("#settings-current-password",t).value="",c("#settings-new-password",t).value="",w("Пароль изменён")}catch(o){w(o.message,"error")}}),t.addEventListener("click",async i=>{const o=i.target.closest("[data-theme-choice]");if(o){const d=o.dataset.themeChoice;He(d),at(".theme-swatch",t).forEach(g=>g.classList.toggle("active",g.dataset.themeChoice===d));try{await Ia(r.me.displayName||r.me.username,d),r.meSettings={...r.meSettings||{},theme:d},w("Тема сохранена")}catch(g){w(g.message,"error")}return}const h=i.target.closest("[data-settings-action]");if(!h)return;const p=h.dataset.settingsAction;if(p==="save-scrobble-prefs"){const d=c("#settings-scrobble-enabled",t).checked,g=c("#settings-scrobble-ytm",t).checked;try{await Ha({scrobbleEnabled:d,scrobbleYtm:g}),r.meSettings={...r.meSettings||{},scrobbleEnabled:d,scrobbleYtm:g};const v=c("#settings-scrobble-ytm",t);v&&(v.disabled=!d),w("Настройки скробблинга сохранены")}catch(v){w(v.message,"error")}return}if(p==="logout"){await fs().catch(()=>{}),location.reload();return}if(p==="rescan"){h.classList.add("spin"),await bs().catch(d=>w(d.message,"error")),setTimeout(()=>{h.classList.remove("spin"),w("Сканирование запущено")},1200);return}if(p==="clear-history"){if(!confirm("Удалить всю историю прослушиваний этого аккаунта?"))return;try{await Rn(),S.meStats=null,r.meStats=null,w("История очищена");const d=await ue();r.meSettings=d.settings}catch(d){w(d.message,"error")}return}if(p==="lastfm-connect"){try{const d=await Vn();window.open(d.url,"_blank","noopener"),w("Подтвердите доступ на Last.fm, затем нажмите «Завершить»")}catch(d){w(d.message,"error")}return}if(p==="lastfm-complete"){try{const d=await Bn();w(`Last.fm подключён${d.username?`: ${d.username}`:""}`);const g=await ue();r.meSettings=g.settings,it(),qt()}catch(d){w(d.message,"error")}return}if(p==="save-lastfm-app"){try{await Oa(c("#settings-lastfm-api-key",t).value.trim(),c("#settings-lastfm-api-secret",t).value.trim());const d=await Ye();r.lastfmConfig=d,r.authConfig=await sa(),w("Ключи Last.fm сохранены в config.toml"),c("#settings-lastfm-api-secret",t).value=""}catch(d){w(d.message,"error")}return}if(p==="clear-lastfm-app"){if(!confirm("Удалить ключи приложения Last.fm из config.toml?"))return;try{await Oa("","",!0),r.lastfmConfig=await Ye(),r.authConfig=await sa(),w("Ключи Last.fm удалены"),it(),qt()}catch(d){w(d.message,"error")}return}if(p==="save-scrobbling"){const d=actionEl.dataset.scope||"both",g={};d!=="lastfm"&&(g.listenbrainzToken=c("#settings-listenbrainz",t).value.trim()),d!=="listenbrainz"&&(g.lastfmSessionKey=c("#settings-lastfm-key",t).value.trim());try{await Ha(g),w(d==="listenbrainz"?"Токен ListenBrainz сохранён":"Last.fm сохранён");const v=await ue();r.meSettings=v.settings}catch(v){w(v.message,"error")}return}if(p==="lb-disconnect"){if(!confirm("Отключить ListenBrainz? Несинхронизированные скробблы останутся в очереди сервера."))return;try{await Cn(),w("ListenBrainz отключён");const d=await ue();r.meSettings=d.settings,it(),qt()}catch(d){w(d.message,"error")}return}if(p==="create-user"){try{await Nn({username:c("#new-user-name",t).value.trim(),password:c("#new-user-password",t).value,displayName:c("#new-user-display",t).value.trim(),isAdmin:c("#new-user-admin",t).checked}),w("Пользователь создан"),it(),qt()}catch(d){w(d.message,"error")}return}if(p==="delete-user"){if(!confirm("Удалить пользователя и все его данные?"))return;try{await Yn(h.dataset.id),w("Пользователь удалён"),it(),qt()}catch(d){w(d.message,"error")}}})}})}function wr(){const e=localStorage.getItem("colorMode")||"dark";return`
    <div class="theme-mode-picker">
      <button class="mode-btn ${e==="dark"?"active":""}" data-action="color-mode" data-mode="dark">
        ${l("moon")} Тёмная
      </button>
      <button class="mode-btn ${e==="light"?"active":""}" data-action="color-mode" data-mode="light">
        ${l("sun")} Светлая
      </button>
      <button class="mode-btn ${e==="auto"?"active":""}" data-action="color-mode" data-mode="auto">
        ${l("settings")} Системная
      </button>
    </div>
    <div class="theme-picker">
      ${Da.map(t=>`<button class="theme-swatch ${r.theme===t.id?"active":""}" data-action="theme" data-theme="${t.id}">
          <span class="swatch-dot theme-${t.id}"></span><span>${t.name}</span>
        </button>`).join("")}
      <label class="theme-swatch custom ${_e.test(r.theme)?"active":""}" title="Свой цвет">
        <input type="color" id="theme-custom" value="${_e.test(r.theme)?r.theme:"#c7a6ff"}" aria-label="Свой цвет" />
        <span>Свой цвет</span>
      </label>
    </div>`}function $r(e){const t=e==null?void 0:e.account;return e!=null&&e.connected?`
      <div class="ytm-account">
        ${t!=null&&t.photo?`<img class="ytm-avatar" src="${b(t.photo)}" alt="" referrerpolicy="no-referrer" />`:`<span class="ytm-avatar fallback">${l("person")}</span>`}
        <div class="ytm-account-main">
          <strong>${b((t==null?void 0:t.name)||"Аккаунт YouTube")}</strong>
          <small>${b((t==null?void 0:t.handle)||"")}${e.updatedAt?` · обновлено ${new Date(e.updatedAt*1e3).toLocaleDateString("ru-RU")}`:""}</small>
        </div>
        <div class="head-actions">
          <button class="btn glass" data-action="ytm-reconnect">${l("refresh")} Обновить cookies</button>
          <button class="btn ghost danger" data-action="ytm-disconnect">${l("logout")} Отключить</button>
        </div>
      </div>`:`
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
      <button class="btn primary" type="submit" id="ytm-connect-submit">${l("check")} Подключить</button>
      <p class="form-error" id="ytm-connect-error" role="alert"></p>
    </form>`}function Sr(e){return`
    <section class="section glass-card">
      <div class="section-head">
        <div>
          <h2>${l("ticket")} Приглашения</h2>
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
        <button class="btn primary" type="submit">${l("add")} Создать код</button>
      </form>
      <div class="invite-list">
        ${e.length?e.map(t=>`<div class="invite-row ${t.valid?"":"expired"}">
                  <span class="invite-code">${b(t.code)}</span>
                  <span class="invite-meta">
                    <small>${b(t.note||"без заметки")} · ${t.uses}/${t.maxUses||"∞"} · ${t.isAdmin?"админ":"слушатель"}</small>
                    <small>${t.expiresAt?`до ${new Date(t.expiresAt*1e3).toLocaleDateString("ru-RU")}`:"без срока"}${t.valid?"":" · недействительно"}</small>
                  </span>
                  <button class="icon-btn" data-action="invite-copy" data-code="${b(t.code)}" title="Скопировать ссылку">${l("link")}</button>
                  <button class="icon-btn" data-action="invite-revoke" data-code="${b(t.code)}" title="Отозвать">${l("delete")}</button>
                </div>`).join(""):'<div class="empty-inline">Пока ни одного приглашения</div>'}
      </div>
    </section>`}async function kr(e){F();const[t,a]=await Promise.all([Ri().catch(()=>({})),va().catch(()=>[])]);if(e!==r.renderSeq)return;S.playlists=a;const s=[{href:"#/artists",icon:"person",title:"Артисты",sub:`${t.artists||0} в библиотеке`},{href:"#/albums",icon:"album",title:"Альбомы",sub:`${t.albums||0} в библиотеке`},{href:"#/tracks",icon:"music",title:"Треки",sub:`${t.tracks||0} в библиотеке`},{href:"#/playlists",icon:"playlist",title:"Плейлисты",sub:`${a.length} ${Y(a.length,"подборка","подборки","подборок")}`},{href:"#/favorites",icon:"heart",title:"Избранное",sub:"Треки, которым вы поставили лайк"},{href:"#/ytm",icon:"ytm",title:"YouTube Music",sub:"Внешний источник: история, лайки, поиск"},{href:"#/live",icon:"radio",title:"Live",sub:"Персональный поток без повторов"},{href:"#/stats",icon:"chart",title:"Статистика",sub:"Часы, артисты и история"}];c("#view").innerHTML=`
    <div class="page library-page">
      <header class="page-head">
        <div>
          <span class="eyebrow">Коллекция</span>
          <h1>Медиатека</h1>
          <p class="muted">${t.tracks||0} ${Y(t.tracks||0,"трек","трека","треков")} · ${Te(t.sizeBytes||0)}</p>
        </div>
        <div class="head-actions">
          <button class="btn glass" data-action="shuffle-library">${l("shuffle")} Перемешать всё</button>
        </div>
      </header>
      <div class="library-grid">
        ${s.map(n=>`<a class="library-tile" href="${n.href}">
              <span class="tile-icon">${l(n.icon)}</span>
              <span class="tile-main"><strong>${n.title}</strong><small>${b(n.sub)}</small></span>
              <span class="tile-arrow">${l("next")}</span>
            </a>`).join("")}
      </div>
    </div>`}const fn=[{id:"account",label:"Аккаунт",icon:"person"},{id:"design",label:"Оформление",icon:"palette"},{id:"ytm",label:"YouTube Music",icon:"ytm"},{id:"invites",label:"Приглашения",icon:"ticket",admin:!0}];function Er(e,t){return`<nav class="subnav" aria-label="Разделы профиля">
    ${fn.filter(s=>!s.admin||t).map(s=>`<a class="subnav-item ${s.id===e?"active":""}"
          href="#/profile?tab=${s.id}">${l(s.icon)} ${s.label}</a>`).join("")}
  </nav>`}async function Tr(e,t=new URLSearchParams){var m,$,x,_,A;F();const a=!!((m=r.me)!=null&&m.isAdmin),s=fn.filter(k=>!k.admin||a),n=t.get("tab")||"account",i=s.some(k=>k.id===n)?n:"account",[o,h]=await Promise.all([i==="ytm"?se().catch(()=>({connected:!1,account:null})):Promise.resolve(r.ytmStatus),i==="invites"&&a?jn().catch(()=>[]):Promise.resolve([])]);if(e!==r.renderSeq)return;i==="ytm"&&(r.ytmStatus=o);const p=`
    <section class="section glass-card">
      <div class="section-head">
        <div>
          <h2>${l("person")} Учётная запись</h2>
          <p class="muted">Данные профиля, пароль и выход с текущего устройства.</p>
        </div>
      </div>
      <dl class="settings-list">
        <div class="settings-row"><dt>Имя</dt><dd>${b(ee())}</dd></div>
        <div class="settings-row"><dt>Логин</dt><dd>@${b((($=r.me)==null?void 0:$.username)||"")}</dd></div>
        <div class="settings-row"><dt>Роль</dt><dd>${a?"администратор":"слушатель"}</dd></div>
      </dl>
      <div class="card-actions">
        <button class="btn primary" data-action="open-settings">${l("settings")} Изменить данные</button>
        <button class="btn ghost danger" data-action="logout">${l("logout")} Выйти</button>
      </div>
    </section>`,d=`
    <section class="section glass-card">
      <h2>${l("palette")} Тема</h2>
      <p class="muted small">Тема сохраняется в аккаунте и применяется на всех устройствах.</p>
      ${wr()}
    </section>
    <section class="section glass-card">
      <h2>${l("expand")} Плотность</h2>
      <p class="muted small">Сколько строк и обложек помещается на экране.</p>
      <div class="theme-mode-picker">
        ${un.map(k=>`<button class="mode-btn ${(r.density||"default")===k.id?"active":""}" data-action="density" data-value="${k.id}">${k.name}</button>`).join("")}
      </div>
    </section>`,g=`
    <section class="section glass-card">
      <div class="section-head">
        <div>
          <h2>${l("ytm")} YouTube Music</h2>
          <p class="muted">Cookies хранятся зашифрованными и используются только для вашего профиля: поиск, лайки и прослушивание.</p>
        </div>
        <span class="status-chip ${o!=null&&o.connected?"on":""}">${o!=null&&o.connected?"подключено":"не подключено"}</span>
      </div>
      ${$r(o||{connected:!1,account:null})}
    </section>`;c("#view").innerHTML=`
    <div class="page profile-page">
      <header class="page-head">
        <div class="profile-identity">
          ${cr(ee(),"user-avatar xl")}
          <div>
            <span class="eyebrow">Профиль</span>
            <h1>${b(ee())}</h1>
            <p class="muted">@${b(((x=r.me)==null?void 0:x.username)||"")}${a?" · администратор":""}</p>
          </div>
        </div>
      </header>

      ${Er(i,a)}

      ${i==="account"?p:""}
      ${i==="design"?d:""}
      ${i==="ytm"?g:""}
      ${i==="invites"&&a?Sr(h):""}
    </div>`;const v=c("#ytm-connect-form");v==null||v.addEventListener("submit",async k=>{k.preventDefault();const D=c("#ytm-connect-submit"),z=c("#ytm-connect-error"),G=c("#ytm-cookies").value.trim();if(z.textContent="",!G){z.textContent="Вставьте cookies";return}D.disabled=!0;try{await Gn(G),w("YouTube Music подключён"),q()}catch(U){z.textContent=U.message||"Не удалось подключить"}finally{D.disabled=!1}});const f=c("#invite-form");f==null||f.addEventListener("submit",async k=>{var D;k.preventDefault();try{const z=await Fn({note:c("#invite-note").value.trim(),expiresInDays:Number(c("#invite-days").value||0),maxUses:Number(c("#invite-uses").value||0),isAdmin:c("#invite-admin").checked});await((D=navigator.clipboard)==null?void 0:D.writeText(ys(z.code)).catch(()=>{})),w("Код создан, ссылка скопирована"),q()}catch(z){w(z.message,"error")}}),(_=c("#theme-custom"))==null||_.addEventListener("input",k=>He(k.target.value)),(A=c("#theme-custom"))==null||A.addEventListener("change",async k=>{await pn(k.target.value),q()})}async function Lr(e){var $,x;F();const t=r.ytmStatus||await se().catch(()=>null);if(e!==r.renderSeq)return;if(r.ytmStatus=t,!(t!=null&&t.connected)){c("#view").innerHTML=`
      <div class="page ytm-page">
        <header class="page-head">
          <div><span class="eyebrow">Источник</span><h1>YouTube Music</h1></div>
        </header>
        <section class="section glass-card empty-state">
          <span class="empty-icon">${l("ytm")}</span>
          <h2>Подключите свой аккаунт</h2>
          <p class="muted">Поиск и лайки YouTube Music будут доступны только вам. Подключение занимает минуту.</p>
          <a class="btn primary" href="#/profile?tab=ytm">${l("settings")} Перейти в профиль</a>
        </section>
      </div>`;return}r.ytmLists={history:[],liked:[],search:[],...r.ytmLists||{}};const a=_=>`<img src="${$t(_.coverArt||_.id,320)}" alt="" loading="lazy" decoding="async" />`,s=(_,A)=>`
    <div class="ytm-shelf">
      ${_.map((k,D)=>`
        <article class="ytm-card" data-action="play-ytm-row" data-list="${A}" data-index="${D}" tabindex="0" role="button" aria-label="Играть: ${b(k.title)}">
          <div class="ytm-card-art">
            ${a(k)}
            <span class="ytm-source-badge">YT</span>
            <span class="ytm-card-play">${l("play")}</span>
          </div>
          <p class="ytm-card-title">${b(k.title)}</p>
          <p class="ytm-card-sub">${b(k.artist||"")}</p>
        </article>`).join("")}
    </div>`,n=(_,A)=>`
    <div class="ytm-rows">
      ${_.map((k,D)=>`
        <div class="ytm-row" data-action="play-ytm-row" data-list="${A}" data-index="${D}" tabindex="0" role="button">
          <span class="ytm-row-index">${D+1}</span>
          <span class="ytm-row-art">${a(k)}</span>
          <span class="ytm-row-text">
            <span class="ytm-row-title">${b(k.title)}</span>
            <span class="ytm-row-sub">${b([k.artist,k.album].filter(Boolean).join(" · "))}</span>
          </span>
          <span class="ytm-source-badge">YT</span>
          <span class="ytm-row-time">${ut(k.duration)}</span>
          <button class="icon-btn" data-action="ytm-radio" data-list="${A}" data-index="${D}" title="Радио по треку: похожие песни">${l("radio")}</button>
          <button class="icon-btn" data-action="ytm-queue-one" data-list="${A}" data-index="${D}" title="В очередь">${l("queue")}</button>
        </div>`).join("")}
    </div>`;c("#view").innerHTML=`
    <div class="page ytm-page">
      <header class="page-head ytm-head">
        <div>
          <span class="eyebrow">Источник</span>
          <h1>YouTube Music</h1>
          <p class="muted">${b((($=t.account)==null?void 0:$.name)||"Подключено")}${(x=t.account)!=null&&x.handle?` · ${b(t.account.handle)}`:""}</p>
        </div>
        <div class="head-actions">
          <button class="icon-btn" data-action="ytm-refresh" title="Обновить данные">${l("refresh")}</button>
          <button class="btn tonal" data-action="ytm-sync-likes">${l("heart")} Синхронизировать лайки</button>
          <button class="btn tonal" data-action="ytm-liked">${l("heart")} Обновить лайки</button>
        </div>
      </header>

      <div class="ytm-toolbar">
        <form id="ytm-search-form" class="ytm-searchbar">
          <label class="ytm-search-field">
            ${l("search")}
            <input id="ytm-search-input" type="search" placeholder="Поиск треков, артистов, альбомов" enterkeyhint="search" autocomplete="off" />
          </label>
          <button class="icon-btn ytm-search-submit" type="submit" title="Искать">${l("search")}</button>
        </form>

        <div class="chip-row ytm-chips">
          ${[["Новинки","новинки музыка 2026"],["Хиты","популярные песни"],["Русское","русская музыка"],["Электроника","electronic mix"],["Лоу-фай","lofi beats"],["Рок","rock classics"],["Джаз","jazz standards"]].map(([_,A])=>`<button class="chip-btn" data-action="ytm-preset" data-query="${b(A)}">${_}</button>`).join("")}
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
            <button class="icon-btn" data-action="ytm-queue-all" data-list="history" title="В очередь">${l("queue")}</button>
            <button class="btn tonal" data-action="ytm-play-all" data-list="history">${l("play")} Слушать все</button>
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
            <button class="icon-btn" data-action="ytm-queue-all" data-list="liked" title="В очередь">${l("queue")}</button>
            <button class="btn tonal" data-action="ytm-play-all" data-list="liked">${l("play")} Слушать все</button>
          </div>
        </div>
        <div id="ytm-liked"></div>
      </section>

      <section class="section" id="ytm-empty" hidden>
        <div class="empty-state">
          <span class="empty-icon">${l("ytm")}</span>
          <h2>Пока пусто</h2>
          <p>Найдите трек через поиск выше — он появится здесь и на главной.</p>
        </div>
      </section>
    </div>`;const i=c("#ytm-search-form"),o=c("#ytm-search-input"),h=c("#ytm-results"),p=c("#ytm-empty"),d=(_,A,k)=>{const D=c(_);if(!D)return;r.ytmLists[A]=k;const z=D.querySelector("div[id]");if(z){if(!k.length){D.hidden=!0,z.innerHTML="";return}D.hidden=!1,z.innerHTML=s(k,A)}},g=(_,A="")=>{r.ytmLists.search=_,h.hidden=!1,h.innerHTML=_.length?`<div class="shelf-head">
          <div>
            <h2>Результаты поиска</h2>
            <p class="muted">${A?`По запросу «${b(A)}» · `:""}поток с YouTube, файл в библиотеку не скачивается</p>
          </div>
          <div class="head-actions">
            <span class="count-pill">${_.length} ${Y(_.length,"трек","трека","треков")}</span>
            <button class="icon-btn" data-action="ytm-queue-all" data-list="search" title="В очередь">${l("queue")}</button>
            <button class="btn tonal" data-action="ytm-play-all" data-list="search">${l("play")} Слушать все</button>
          </div>
        </div>${n(_,"search")}`:`<div class="empty-inline">Ничего не найдено${A?` по запросу «${b(A)}»`:""}</div>`,p&&(p.hidden=!0)},v=async({likes:_=!0}={})=>{var G;const[A,k]=await Promise.allSettled([Ss(40),_?$s(50):Promise.resolve(null)]);if(e!==r.renderSeq)return;A.status==="fulfilled"&&d("#ytm-history-section","history",A.value),k.status==="fulfilled"&&k.value&&d("#ytm-liked-section","liked",k.value);const D=!(r.ytmLists.history||[]).length&&!(r.ytmLists.liked||[]).length;p&&(p.hidden=!D);const z=[A,k].find(U=>U.status==="rejected");z&&(((G=z.reason)==null?void 0:G.status)??0)>=500&&w(`YouTube Music не ответил: ${z.reason.message}`,"warn")};r.ytmPage={renderShelf:d,renderResults:g,reload:v};const f=async()=>{const _=o.value.trim();if(_){h.hidden=!1,h.innerHTML=`<div class="skel-rows">${'<div class="skeleton skeleton-line"></div>'.repeat(5)}</div>`;try{const A=await ws(_);if(e!==r.renderSeq)return;g(A,_)}catch(A){if(pt(A))return;h.innerHTML=`<div class="empty-inline">${b(A.message)} <button class="btn ghost" data-action="ytm-retry">${l("refresh")} Повторить</button></div>`}}};i.addEventListener("submit",_=>{_.preventDefault(),f()});let m;o.addEventListener("input",()=>{clearTimeout(m),m=setTimeout(()=>{o.value.trim().length>=2&&f()},500)}),v()}document.addEventListener("click",async e=>{var s,n,i,o,h,p,d,g,v;const t=e.target.closest("[data-action]");if(!t)return;const a=t.dataset.action;if(a==="open"){location.hash=t.dataset.href;return}if(a==="play-row"){const f=Number(t.dataset.index);if(e.target.closest('[data-action="like"], [data-action="dislike"], [data-action="add-to-playlist"]'))return;Z(!1),await u.playTracks(r.currentTracks,f);return}if(a==="play-list-row"){const f=Number(t.dataset.index);if(e.target.closest('[data-action="like"], [data-action="dislike"], [data-action="add-to-playlist"]'))return;const m=(s=r.lists)==null?void 0:s[t.dataset.list];if(!(m!=null&&m.length))return;Z(!1),await u.playTracks(m,f);return}if(a==="play-ytm-row"){const f=Number(t.dataset.index);if(e.target.closest('[data-action="like"], [data-action="dislike"], [data-action="add-to-playlist"], [data-action="ytm-radio"]'))return;const m=(n=r.ytmLists)==null?void 0:n[t.dataset.list];if(!(m!=null&&m.length))return;Z(!1),await u.playTracks(m,f);return}if(a==="ytm-radio"){const f=(i=r.ytmLists)==null?void 0:i[t.dataset.list],m=f==null?void 0:f[Number(t.dataset.index)];if(!((o=m==null?void 0:m.id)!=null&&o.startsWith("ytm-")))return;w(`Строю радио по «${m.title}»…`);try{const $=await Qn(m.id.slice(4));if(!$.length)return w("Радио пустое — YouTube не ответил","warn");Z(!1),await u.playTracks($,0),w(`Радио по «${m.title}»: ${$.length} трек(ов)`)}catch{w("Радио не построилось — проверьте YouTube Music в профиле","warn")}return}if(a==="ytm-queue-one"){const f=(h=r.ytmLists)==null?void 0:h[t.dataset.list],m=f==null?void 0:f[Number(t.dataset.index)];if(!m)return;u.enqueue([m]),w(`«${m.title}» в очереди`);return}if(a==="ytm-play-all"||a==="ytm-queue-all"){const f=(p=r.ytmLists)==null?void 0:p[t.dataset.list];if(!(f!=null&&f.length))return w("Список пуст","warn");if(a==="ytm-play-all")Z(!1),await u.playTracks(f,0);else{const m=u.enqueue(f);w(`В очередь добавлено: ${m}`)}return}if(a==="ytm-retry"){(d=c("#ytm-search-form"))==null||d.requestSubmit();return}if(a==="play-all"){if(!r.currentTracks.length)return w("Список пуст","warn");Z(!1),await u.playTracks(r.currentTracks,0);return}if(a==="shuffle-all"){if(!r.currentTracks.length)return w("Список пуст","warn");Z(!1),await u.playTracks(r.currentTracks,0,{shuffle:!0});return}if(a==="shuffle-library"){const f=await Ea();r.currentTracks=f,await u.playTracks(f,0,{shuffle:!0});return}if(a==="start-live"){await fr();return}if(a==="play-mix"){await mr(Number(t.dataset.index));return}if(a==="open-settings"){await qt();return}if(a==="theme"){await pn(t.dataset.theme),at('[data-action="theme"]').forEach(f=>f.classList.toggle("active",f.dataset.theme===r.theme));return}if(a==="color-mode"){const f=t.dataset.mode;localStorage.setItem("colorMode",f),pa(f),at('[data-action="color-mode"]').forEach(m=>m.classList.toggle("active",m.dataset.mode===f)),w(`Режим: ${f==="dark"?"тёмный":f==="light"?"светлый":"системный"}`);return}if(a==="toggle-password"){const f=document.getElementById(t.dataset.target);if(!f)return;const m=f.type==="password";f.type=m?"text":"password",t.innerHTML=l(m?"eyeOff":"eye"),t.setAttribute("aria-label",m?"Скрыть пароль":"Показать пароль");return}if(a==="density"){const f=t.dataset.value;hn(f),at('[data-action="density"]').forEach(m=>m.classList.toggle("active",m.dataset.value===f));return}if(a==="logout"){await fs().catch(()=>{}),location.reload();return}if(a==="ytm-disconnect"){if(!confirm("Отключить YouTube Music? Cookies и скачанный кэш этого профиля будут удалены."))return;try{await Jn(),r.ytmStatus={connected:!1,account:null},w("YouTube Music отключён"),q()}catch(f){w(f.message,"error")}return}if(a==="ytm-reconnect"){r.ytmStatus={connected:!1,account:null},c("#view").innerHTML="",q();return}if(a==="run-search"){ua(t.dataset.query||"");return}if(a==="clear-searches"){localStorage.removeItem(La),q();return}if(a==="ytm-preset"){const f=t.dataset.query||"";if(!f)return;const m=c("#ytm-results");m&&(m.hidden=!1,m.innerHTML=`<div class="empty-inline">Ищу «${b(f)}»…</div>`);try{const $=await ws(f);r.ytmPage?r.ytmPage.renderResults($,f):m&&(m.innerHTML=$.length?`<div class="section-head"><h2>${l("search")} ${b(f)}</h2><span class="muted small">${$.length}</span></div>${ot($,{showCover:!0,rowAction:"play-ytm-row",rowList:"search"})}`:'<div class="empty-inline">Ничего не найдено</div>')}catch($){if(pt($))return;m&&(m.innerHTML=`<div class="empty-inline">${b($.message)}</div>`)}return}if(a==="ytm-liked"){const f=c("#ytm-liked");f&&(f.innerHTML='<div class="empty-inline">Загружаю лайки…</div>');try{const m=await $s(200);r.ytmPage&&r.ytmPage.renderShelf("#ytm-liked-section","liked",m),m.length?w(`Лайков: ${m.length}`):w("В YouTube Music пока нет лайков","warn")}catch(m){if(pt(m))return;f&&(f.innerHTML=`<div class="empty-inline">${b(m.message)}</div>`)}return}if(a==="ytm-refresh"){r.ytmPage?await r.ytmPage.reload():q(),w("Данные обновлены");return}if(a==="ytm-sync-likes"){const f=t;f&&(f.disabled=!0);try{const m=await Kn();S.favorites=null,S.ratings=null,S.meStats=null,r.ytmPage&&await r.ytmPage.reload({likes:!0}),location.hash.startsWith("#/favorites")&&q();const $=[`на YouTube: ${m.likedOnYouTube??0}`,`в избранное: ${m.addedLocal||0}`];m.removedLocal&&$.push(`убрано из избранного: ${m.removedLocal}`),$.push(`в YouTube: ${m.addedYouTube||0}`),m.removedYouTube&&$.push(`снято в YouTube: ${m.removedYouTube}`),m.failed&&$.push(`не удалось: ${m.failed}`),w(`Лайки синхронизированы · ${$.join(" · ")}`)}catch(m){pt(m)||w(m.message,"error")}finally{f!=null&&f.isConnected&&(f.disabled=!1)}return}if(a==="invite-copy"){await((g=navigator.clipboard)==null?void 0:g.writeText(ys(t.dataset.code)).catch(()=>{})),w("Ссылка скопирована");return}if(a==="invite-revoke"){if(!confirm("Отозвать приглашение?"))return;try{await Un(t.dataset.code),w("Приглашение отозвано"),q()}catch(f){w(f.message,"error")}return}if(a==="play-album"){e.stopPropagation(),Z(!1),await nr(t.dataset.id);return}if(a==="play-artist"){Z(!1),await ss(t.dataset.id,!1);return}if(a==="shuffle-artist"){Z(!1),await ss(t.dataset.id,!0);return}if(a==="like"){e.stopPropagation(),await Le(t.dataset.id);return}if(a==="like-current"){u.track&&await Le(u.track.id),Rt();return}if(a==="dislike"){e.stopPropagation(),await ns(t.dataset.id);return}if(a==="dislike-current"){u.track&&await ns(u.track.id),Rt();return}if(a==="add-to-playlist"){e.stopPropagation(),await ir(t.dataset.id);return}if(a==="remove-from-playlist"){e.stopPropagation();try{await kn(t.dataset.playlist,Number(t.dataset.index)),w("Трек убран из плейлиста"),q()}catch(f){w(f.message,"error")}return}if(a==="resume"){u.track?(u.clearRestored(),await u.toggle()):r.currentTracks.length&&await u.playTracks(r.currentTracks,0),location.hash.startsWith("#/home")&&q();return}if(a==="toggle"){!u.track&&r.currentTracks.length?await u.playTracks(r.currentTracks,0):await u.toggle();return}if(a==="prev")return u.previous();if(a==="next")return u.next();if(a==="shuffle")return u.toggleShuffle();if(a==="repeat")return u.cycleRepeat();if(a==="mute")return u.toggleMute();if(a==="nowplaying")return Ot(r.npTab);if(a==="open-lyrics")return Ot("lyrics");if(a==="open-eq")return Ot("eq");if(a==="open-queue")return Ot("queue");if(a==="close-np")return Me();if(a==="jump-album"){(v=u.track)!=null&&v.albumId&&(Me(),location.hash=`#/album/${u.track.albumId}`);return}if(a==="play-queue"){Z(!1),await u.playAt(Number(t.dataset.index));return}if(a==="new-playlist")return e.preventDefault(),rr();if(a==="delete-playlist"){if(!confirm("Удалить этот плейлист?"))return;await En(t.dataset.id),w("Плейлист удалён"),S.playlists=null,location.hash="#/playlists";return}if(a==="reload")return q();if(a==="reset-eq"){u.resetEq(),Ie(c("#np-panel"));return}if(a==="refresh-lyrics"){if(!u.track)return;r.lyricsRefresh=!0,r.lyricsTrackId=null,Zs(c("#np-panel"),u.track);return}});c("#np").addEventListener("click",e=>{const t=e.target.closest("[data-np-tab]");t&&lr(t.dataset.npTab);const a=e.target.closest("[data-eq-preset]");a&&(u.applyEqPreset(a.dataset.eqPreset),Ie(c("#np-panel")))});c("#np").addEventListener("input",e=>{if(e.target.id==="np-seek"){u.seekTo(Number(e.target.value)),At();return}if(e.target.id==="np-volume"){u.setVolume(Number(e.target.value)),le();return}});c("#np").addEventListener("change",e=>{var t;e.target.id==="eq-enabled"&&(u.setEqEnabled(e.target.checked),(t=c(".eq"))==null||t.classList.toggle("disabled",!e.target.checked))});c("#seek").addEventListener("input",e=>{u.seekTo(Number(e.target.value)),At()});c("#volume").addEventListener("input",e=>{u.setVolume(Number(e.target.value)),le()});document.addEventListener("wheel",e=>{var i,o;const t=(o=(i=e.target).closest)==null?void 0:o.call(i,".volume, .np-volume");if(!t||e.ctrlKey||e.metaKey)return;e.preventDefault();const a=e.deltaY<0?5:-5,s=Math.min(100,Math.max(0,u.volumePercent+a));if(s===u.volumePercent)return;u.setVolume(s);const n=t.querySelector('input[type="range"]');n&&(n.value=String(s)),le()},{passive:!1});document.addEventListener("keydown",e=>{var a,s;if(e.key!=="Enter")return;const t=(s=(a=e.target).closest)==null?void 0:s.call(a,".ytm-card, .ytm-row");t&&(e.preventDefault(),t.click())});document.addEventListener("keydown",e=>{var a;const t=["INPUT","TEXTAREA"].includes((a=document.activeElement)==null?void 0:a.tagName);e.code==="Space"&&!t&&u.track&&(e.preventDefault(),u.toggle()),e.key==="ArrowRight"&&!t&&e.shiftKey&&u.seekBy(5),e.key==="ArrowLeft"&&!t&&e.shiftKey&&u.seekBy(-5),t||(e.key.toLowerCase()==="l"&&u.track&&(e.preventDefault(),Le(u.track.id)),e.key.toLowerCase()==="n"&&(e.preventDefault(),u.next()),e.key.toLowerCase()==="p"&&!e.ctrlKey&&!e.metaKey&&(e.preventDefault(),u.previous()),e.key.toLowerCase()==="m"&&(e.preventDefault(),u.toggleMute()),e.key.toLowerCase()==="s"&&(e.preventDefault(),u.toggleShuffle()),e.key.toLowerCase()==="r"&&(e.preventDefault(),u.cycleRepeat()),e.key==="?"&&(e.preventDefault(),or())),(e.ctrlKey||e.metaKey)&&e.key.toLowerCase()==="k"&&(e.preventDefault(),c("#search-input").focus()),e.key==="Escape"&&(c("#modal-root").innerHTML?it():Me())});let xe=0,Ae=0,Pe=0;c("#playerbar").addEventListener("touchstart",e=>{xe=e.touches[0].clientY,Ae=e.touches[0].clientX,Pe=Date.now()});c("#playerbar").addEventListener("touchend",e=>{const t=e.changedTouches[0].clientY,a=e.changedTouches[0].clientX,s=xe-t,n=Math.abs(a-Ae),i=Date.now()-Pe;s>80&&i<300&&n<50&&(e.preventDefault(),Ot(r.npTab||"lyrics"))});const ta=c(".np-sheet");ta&&(ta.addEventListener("touchstart",e=>{e.target.closest('.np-seek-bar, .eq-band, input[type="range"]')||(xe=e.touches[0].clientY,Ae=e.touches[0].clientX,Pe=Date.now())}),ta.addEventListener("touchend",e=>{const t=e.changedTouches[0].clientY,a=e.changedTouches[0].clientX,s=t-xe,n=Math.abs(a-Ae),i=Date.now()-Pe;s>100&&i<300&&n<50&&(e.preventDefault(),Me())}));let ea=0,aa=null;c("#pb-cover").addEventListener("touchend",e=>{const t=Date.now(),a=e.target;if(t-ea<300&&a===aa){if(e.preventDefault(),u.track){Le(u.track.id);const s=c("#pb-cover");s.style.transform="scale(0.92)",setTimeout(()=>{s.style.transform=""},150)}ea=0,aa=null}else ea=t,aa=a});let et=null;function mn(e,t){const a=e.getBoundingClientRect(),s=Math.min(1,Math.max(0,(t-a.top)/a.height));return Math.round(12-s*24)}function Mr(e,t){const a=Number(e.dataset.eqBand),s=(12-t)/24*100,n=e.querySelector(".eq-thumb"),i=e.querySelector(".eq-fill");n&&(n.style.top=`${s}%`),i&&(i.style.top=`${Math.min(s,50)}%`,i.style.height=`${Math.abs(50-s)}%`),e.setAttribute("aria-valuenow",String(t));const o=c(`#eq-val-${a}`);o&&(o.textContent=`${t>0?"+":""}${t}`)}function Ne(e,t,a){const s=Number(e.dataset.eqBand);Mr(e,t),u.eqState.gains[s]=t,u.setEqGain(s,t),a&&(u.eqState.preset="custom",at(".eq-presets .chip-btn").forEach(n=>n.classList.toggle("active",n.dataset.eqPreset==="custom")))}document.addEventListener("pointerdown",e=>{var a;const t=e.target.closest(".eq-track");t&&(e.preventDefault(),et={el:t,value:mn(t,e.clientY)},(a=t.setPointerCapture)==null||a.call(t,e.pointerId),Ne(t,et.value,!1))});document.addEventListener("pointermove",e=>{et&&(e.preventDefault(),et.value=mn(et.el,e.clientY),Ne(et.el,et.value,!1))});document.addEventListener("pointerup",()=>{et&&(Ne(et.el,et.value,!0),et=null)});document.addEventListener("pointercancel",()=>{et=null});document.addEventListener("keydown",e=>{var n,i;const t=(i=(n=e.target).closest)==null?void 0:i.call(n,".eq-track");if(!t)return;const a=e.key==="ArrowUp"?1:e.key==="ArrowDown"?-1:0;if(!a)return;e.preventDefault();const s=Number(t.getAttribute("aria-valuenow"))||0;Ne(t,Math.max(-12,Math.min(12,s+a)),!0)});const ae=c("#search-input");let ls;ae.addEventListener("input",()=>{clearTimeout(ls);const e=ae.value.trim();e.length!==0&&(ls=setTimeout(()=>{e.length>=2&&(location.hash=`#/search?q=${encodeURIComponent(e)}`)},350))});ae.addEventListener("keydown",e=>{if(e.key==="Enter"){const t=ae.value.trim();if(!t)return;ae.blur(),Gs(t);const a=`#/search?q=${encodeURIComponent(t)}`;location.hash===a?q():location.hash=a}});c("#rescan-btn").addEventListener("click",async()=>{c("#rescan-btn").classList.add("spin");const e=Date.now();try{await bs(),setTimeout(async()=>{c("#rescan-btn").classList.remove("spin"),await Bi()},Math.max(2500,Date.now()-e))}catch(t){c("#rescan-btn").classList.remove("spin"),pt(t)||w(t.message,"error")}});c("#np-pill").addEventListener("click",()=>Ot(r.npTab));u.addEventListener("track",()=>{Ma(),r.npOpen&&Rt(),oe(),At()});u.addEventListener("time",()=>{At()});u.addEventListener("buffer",sn);u.addEventListener("state",oe);u.addEventListener("mode",_a);u.addEventListener("volume",le);u.addEventListener("eq",()=>{r.npTab==="eq"&&r.npOpen&&Ie(c("#np-panel"))});u.addEventListener("error",e=>{if(window.matchMedia("(max-width: 700px)").matches){const t=c("#pb-artist");t&&(t.textContent="Поток недоступен",t.title=e.detail,t.classList.add("pb-error"));return}w(e.detail,"error")});document.addEventListener("error",e=>{e.target instanceof HTMLImageElement&&(e.target.style.display="none")},!0);window.addEventListener("hashchange",q);let cs;u.addEventListener("track",()=>{location.hash.startsWith("#/ytm")&&(clearTimeout(cs),cs=setTimeout(()=>{var e;return(e=r.ytmPage)==null?void 0:e.reload({likes:!1})},1500))});document.addEventListener("click",e=>{var n,i;const t=(i=(n=e.target).closest)==null?void 0:i.call(n,"a[data-nav]");if(!t)return;const a=t.getAttribute("href"),s=location.hash||"#/home";a===s&&(e.preventDefault(),q())});document.addEventListener("visibilitychange",()=>{var e;document.visibilityState==="visible"&&location.hash.startsWith("#/ytm")&&((e=r.ytmPage)==null||e.reload({likes:!1}))});u.addEventListener("queueend",async()=>{if(!(!r.liveMode||!r.liveSessionId))try{const e=await gs(r.liveSessionId,25),t=Ys(u.queue,e);if(!t.length){w("Live: новых треков не нашлось","warn");return}u.appendTracks(t),Ca.clearBackoff(),Ks(),await u.next(!0)}catch(e){pt(e)||w(e.message,"error")}});function ce(e,t){var s;if(!r.liveMode||!r.liveSessionId||!e)return;const a=Math.round((((s=u.audio)==null?void 0:s.currentTime)||0)*1e3);qn(r.liveSessionId,e.id,t,a).catch(()=>{})}u.addEventListener("track",e=>ce(e.detail,"play"));u.addEventListener("finish",e=>ce(e.detail,"finish"));u.addEventListener("skip",e=>ce(e.detail,"skip"));c("#auth-toggle-register").addEventListener("click",()=>{var e;return xa(((e=c("#register-invite"))==null?void 0:e.value)||"")});c("#auth-toggle-login").addEventListener("click",()=>{location.hash.startsWith("#/register")&&(location.hash="#/home"),xt()});c("#register-invite").addEventListener("change",()=>{const e=c("#register-invite").value.trim();e&&xa(e)});const _r=[["register-invite",0],["register-username",3],["register-password",6]];function xr(){let e=null;for(const[t,a]of _r){const s=c(`#${t}`),n=c(`#${t}-error`),i=s.value.trim();let o="";i?i.length<a&&(o=`Минимум ${a} ${Y(a,"символ","символа","символов")}`):o="Обязательное поле",n.textContent=o,s.classList.toggle("invalid",!!o),o?(s.setAttribute("aria-invalid","true"),e=e||s):s.removeAttribute("aria-invalid")}return e&&e.focus(),!e}c("#register-form").addEventListener("input",e=>{const t=e.target.closest(".input"),a=t&&c(`#${t.id}-error`);a&&(a.textContent="",t.classList.remove("invalid"),t.removeAttribute("aria-invalid"))});c("#register-form").addEventListener("submit",async e=>{e.preventDefault();const t=c("#register-submit"),a=c("#register-error");if(a.textContent="",!!xr()){t.disabled=!0;try{await Wn({invite:c("#register-invite").value.trim(),username:c("#register-username").value.trim(),password:c("#register-password").value,displayName:c("#register-display").value.trim()}),location.hash="#/home",await Aa()}catch(s){a.textContent=s.message||"Не удалось зарегистрироваться"}finally{t.disabled=!1}}});c("#login-form").addEventListener("submit",async e=>{e.preventDefault();const t=c("#login-submit"),a=c("#login-error");if(a.textContent="",t.getAttribute("aria-busy")!=="true"){t.setAttribute("aria-busy","true");try{await _n(c("#login-username").value.trim(),c("#login-password").value),await Aa()}catch(s){a.textContent=s.message||"Не удалось войти"}finally{t.removeAttribute("aria-busy")}}});document.addEventListener("keydown",e=>{var t,a;e.key==="Enter"&&!c("#auth-screen").hidden&&((t=document.activeElement)==null?void 0:t.id)==="login-username"&&((a=c("#login-password"))==null||a.focus())});window.addEventListener("pagehide",()=>{u.playId&&u._finalizePlay(!1)});le();_a();oe();At();Aa();
