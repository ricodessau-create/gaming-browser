/* eslint-disable @typescript-eslint/no-unused-expressions, @typescript-eslint/no-unused-vars */
/* global document, CSSStyleSheet */
// Blendet Werbeflächen und Cookie-Banner nur aus. Es wird nichts angeklickt, also auch
// keine Einwilligung erteilt.
(function () {
  "use strict";
  var hide = [
    // Werbeflächen
    "ins.adsbygoogle", "[data-ad-slot]", "[id^='div-gpt-ad']", "[id^='google_ads_iframe']",
    "iframe[src*='doubleclick.net']", "iframe[src*='googlesyndication.com']",
    "[id^='taboola-']", ".trc_related_container", ".OUTBRAIN", "[data-widget-id^='AR_']",
    // Cookie-Banner verbreiteter Anbieter
    "#onetrust-consent-sdk", "#CybotCookiebotDialog", "#CybotCookiebotDialogBodyUnderlay",
    "#usercentrics-root", "#usercentrics-cmp-ui", "#didomi-host", ".qc-cmp2-container",
    "#cmpbox", "#cmpbox2", "#BorlabsCookieBox", "#cmplz-cookiebanner-container",
    ".cky-consent-container", ".cky-overlay", "#cookie-law-info-bar", "#cookie-notice",
    ".cc-window.cc-banner", ".klaro .cookie-notice", ".fc-consent-root"
  ];
  // Manche Banner sperren das Scrollen; nach dem Ausblenden wieder freigeben.
  var unlock = [
    "body.didomi-popup-open", "body.ot-overflow-hidden", "body.qc-cmp2-ui-showing",
    "body.fc-consent-root", "body:has(> .fc-consent-root)", "body:has(#CybotCookiebotDialog)",
    "body:has(#BorlabsCookieBox)"
  ];
  var css = "";
  // Einzeln, damit ein unbekannter Selektor nicht alle anderen mitreißt.
  hide.forEach(function (selector) { css += selector + "{display:none !important}"; });
  unlock.forEach(function (selector) { css += selector + "{overflow:auto !important}"; });
  try {
    // Unabhängig von der Content-Security-Policy der Seite.
    var sheet = new CSSStyleSheet();
    sheet.replaceSync(css);
    document.adoptedStyleSheets = document.adoptedStyleSheets.concat(sheet);
  } catch (_) {
    var style = document.createElement("style");
    style.textContent = css;
    (document.head || document.documentElement).appendChild(style);
  }
})
