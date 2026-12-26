/* eslint-disable @typescript-eslint/no-unused-expressions */
/* global window, document, HTMLInputElement, Event */
// Trägt Zugangsdaten ein, nachdem der Nutzer „Ausfüllen“ geklickt hat. Nur in der Hauptseite
// und nur, wenn die Herkunft noch stimmt. Es wird nichts abgeschickt.
(function (origin, username, password) {
  "use strict";
  if (window.location.origin !== origin) return;
  var setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set;
  var visible = function (input) {
    return !input.disabled && !input.readOnly && input.getClientRects().length > 0;
  };
  var put = function (input, value) {
    setter.call(input, value);
    input.dispatchEvent(new Event("input", { bubbles: true }));
    input.dispatchEvent(new Event("change", { bubbles: true }));
  };
  var inputs = Array.prototype.filter.call(document.querySelectorAll("input"), visible);
  var secret = inputs.find(function (input) { return input.type === "password"; });
  var isName = function (input) { return ["text", "email", "tel"].indexOf(input.type) >= 0; };
  var name = null;
  if (secret) {
    var before = inputs.slice(0, inputs.indexOf(secret)).filter(function (input) {
      return isName(input) && input.form === secret.form;
    });
    name = before[before.length - 1] || null;
  } else {
    // Zweistufige Anmeldung: zuerst nur der Benutzername.
    name = inputs.find(function (input) {
      return isName(input) && (input.autocomplete === "username" || input.type === "email");
    }) || null;
  }
  if (name && username) put(name, username);
  if (secret) put(secret, password);
})
