/* eslint-disable @typescript-eslint/no-unused-expressions, @typescript-eslint/no-unused-vars, no-empty */
/* global window, document, CSSStyleSheet */
// Überspringt Werbung auf YouTube, soweit sie im Player als Werbung markiert ist, und blendet
// Werbekacheln aus. YouTube ändert seine Seite oft; eine Garantie gibt es nicht.
(function () {
  "use strict";
  var host = window.location.hostname;
  if (!/(^|\.)(youtube\.com|youtube-nocookie\.com)$/.test(host)) return;
  var css = [
    "ytd-ad-slot-renderer", "ytd-banner-promo-renderer", "ytd-promoted-sparkles-web-renderer",
    "ytd-in-feed-ad-layout-renderer", "ytd-player-legacy-desktop-watch-ads-renderer",
    "#masthead-ad", "#player-ads", ".ytp-ad-overlay-container", "ytm-promoted-sparkles-web-renderer"
  ].map(function (selector) { return selector + "{display:none !important}"; }).join("");
  try {
    var sheet = new CSSStyleSheet();
    sheet.replaceSync(css);
    document.adoptedStyleSheets = document.adoptedStyleSheets.concat(sheet);
  } catch (_) {}
  var mutedByUs = null;
  window.setInterval(function () {
    var player = document.querySelector(".html5-video-player");
    var video = player && player.querySelector("video");
    if (!video) return;
    if (player.classList.contains("ad-showing")) {
      if (mutedByUs !== video) {
        if (!video.muted) { video.muted = true; mutedByUs = video; }
      }
      if (isFinite(video.duration) && video.duration > 0) video.currentTime = video.duration;
      var skip = player.querySelector(
        ".ytp-ad-skip-button, .ytp-ad-skip-button-modern, .ytp-skip-ad-button");
      if (skip) skip.click();
    } else if (mutedByUs) {
      mutedByUs.muted = false;
      mutedByUs = null;
    }
  }, 250);
})
