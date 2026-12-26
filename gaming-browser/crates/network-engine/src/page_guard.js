/* eslint-disable @typescript-eslint/no-unused-expressions, @typescript-eslint/no-unused-vars, no-empty */
/* global window, document, navigator, DOMException, Document, HTMLMediaElement, HTMLCanvasElement, Clipboard, Navigator, CanvasRenderingContext2D */
(function (off) {
  "use strict";
  var lock = function (target, name, descriptor) {
    try {
      descriptor.configurable = false;
      Object.defineProperty(target, name, descriptor);
    } catch (_) {}
  };
  var value = function (v) { return { value: v, writable: false }; };
  var active = function () {
    return !!(navigator.userActivation && navigator.userActivation.isActive);
  };
  var denied = function () {
    return Promise.reject(new DOMException("Blockiert durch Andromeda", "NotAllowedError"));
  };

  if (off.cookies && window.Document) {
    lock(Document.prototype, "cookie", { get: function () { return ""; }, set: function () {} });
  }
  if (off.popups) {
    var open = window.open;
    lock(window, "open", value(function () {
      return active() ? open.apply(window, arguments) : null;
    }));
  }
  if (off.autoplay && window.HTMLMediaElement) {
    var clicked = false;
    ["pointerdown", "keydown"].forEach(function (type) {
      window.addEventListener(type, function (event) {
        if (event.isTrusted) clicked = true;
      }, true);
    });
    var play = HTMLMediaElement.prototype.play;
    lock(HTMLMediaElement.prototype, "play", value(function () {
      return clicked || active() ? play.apply(this, arguments) : denied();
    }));
    document.addEventListener("play", function (event) {
      if (!clicked && !active() && event.target && event.target.pause) event.target.pause();
    }, true);
  }
  if (off.clipboard && window.Clipboard) {
    ["read", "readText", "write", "writeText"].forEach(function (name) {
      lock(Clipboard.prototype, name, value(denied));
    });
  }
  if (off.webrtc) {
    ["RTCPeerConnection", "webkitRTCPeerConnection", "RTCDataChannel"].forEach(function (name) {
      lock(window, name, value(undefined));
    });
  }
  if (off.fingerprint) {
    lock(Navigator.prototype, "hardwareConcurrency", { get: function () { return 4; } });
    lock(Navigator.prototype, "deviceMemory", { get: function () { return 8; } });
    var seed = (Math.random() * 0xffffffff) >>> 0;
    var noise = function (data) {
      for (var i = 0; i < data.length; i += 4 * 97) data[i] ^= (seed >>> (i % 31)) & 1;
    };
    if (window.CanvasRenderingContext2D) {
      var read = CanvasRenderingContext2D.prototype.getImageData;
      lock(CanvasRenderingContext2D.prototype, "getImageData", value(function () {
        var image = read.apply(this, arguments);
        noise(image.data);
        return image;
      }));
      var toDataURL = HTMLCanvasElement.prototype.toDataURL;
      lock(HTMLCanvasElement.prototype, "toDataURL", value(function () {
        try {
          if (this.width && this.height) {
            var copy = document.createElement("canvas");
            copy.width = this.width;
            copy.height = this.height;
            var context = copy.getContext("2d");
            context.drawImage(this, 0, 0);
            var image = read.call(context, 0, 0, copy.width, copy.height);
            noise(image.data);
            context.putImageData(image, 0, 0);
            return toDataURL.apply(copy, arguments);
          }
        } catch (_) {}
        return toDataURL.apply(this, arguments);
      }));
    }
    [window.WebGLRenderingContext, window.WebGL2RenderingContext].forEach(function (gl) {
      if (!gl) return;
      var parameter = gl.prototype.getParameter;
      lock(gl.prototype, "getParameter", value(function (name) {
        if (name === 37445) return "Andromeda";
        if (name === 37446) return "Andromeda Renderer";
        return parameter.call(this, name);
      }));
    });
  }
})
