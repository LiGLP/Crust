/* Crust Shields – Fingerprinting-Schutz ("Farbling", wie bei Brave).
 * Kleine, pro Seitenaufruf zufaellige Aenderungen an Canvas, Audio und Geraetedaten:
 * Seiten bleiben benutzbar, ein eindeutiger Fingerabdruck wird aber unbrauchbar.
 * Modus: 0 = aggressiv, 1 = standard, 2 = aus. Pro Seite ueberschreibbar ueber localStorage['__crust_fp']. */
(function () {
  'use strict';
  try {
    var mode = __CRUST_FP_DEFAULT__;
    try { var v = localStorage.getItem('__crust_fp'); if (v !== null) mode = parseInt(v, 10); } catch (e) {}
    if (mode !== 0 && mode !== 1) return;

    var seed = (Math.random() * 4294967296) >>> 0;
    function h(i) {                                   // stabiler Zufall pro Seite und Position
      var x = (Math.imul(i + 1, 2654435761) ^ seed) >>> 0;
      x ^= x >>> 13; x = Math.imul(x, 1274126177) >>> 0; x ^= x >>> 16;
      return x >>> 0;
    }
    function def(obj, name, getter) {
      try { Object.defineProperty(obj, name, { get: getter, configurable: true }); } catch (e) {}
    }

    /* Canvas: jeder 24. Pixel wird um 1 Stufe verschoben */
    function noise(d) {
      for (var i = 0; i < d.length; i += 4) {
        var r = h(i);
        if ((r & 31) === 0) { var c = i + (r >>> 8) % 3; d[c] = d[c] + (((r >>> 12) & 1) ? 1 : -1); }
      }
    }
    var gid = CanvasRenderingContext2D.prototype.getImageData;
    CanvasRenderingContext2D.prototype.getImageData = function () {
      var img = gid.apply(this, arguments); noise(img.data); return img;
    };
    function farbled(canvas) {                         // Kopie mit Rauschen, Original bleibt unveraendert
      if (!canvas.width || !canvas.height || canvas.width * canvas.height > 4000000) return null;
      var c = document.createElement('canvas'); c.width = canvas.width; c.height = canvas.height;
      var x = c.getContext('2d'); x.drawImage(canvas, 0, 0);
      var img = gid.call(x, 0, 0, c.width, c.height); noise(img.data); x.putImageData(img, 0, 0);
      return c;
    }
    var tdu = HTMLCanvasElement.prototype.toDataURL;
    HTMLCanvasElement.prototype.toDataURL = function () {
      try { var c = farbled(this); if (c) return tdu.apply(c, arguments); } catch (e) {}
      return tdu.apply(this, arguments);
    };
    var tb = HTMLCanvasElement.prototype.toBlob;
    HTMLCanvasElement.prototype.toBlob = function () {
      try { var c = farbled(this); if (c) return tb.apply(c, arguments); } catch (e) {}
      return tb.apply(this, arguments);
    };

    /* Audio: winziges Rauschen in den Abtastwerten */
    if (window.AudioBuffer) {
      var gcd = AudioBuffer.prototype.getChannelData, seen = new WeakSet();
      AudioBuffer.prototype.getChannelData = function () {
        var a = gcd.apply(this, arguments);
        if (!seen.has(a)) { seen.add(a); for (var i = 0; i < a.length; i += 97) a[i] += ((h(i) & 1) ? 1 : -1) * 1e-7; }
        return a;
      };
    }

    /* Geraetedaten vergroebern */
    var hc = navigator.hardwareConcurrency || 4;
    def(Navigator.prototype, 'hardwareConcurrency', function () { return Math.max(2, Math.min(hc, 4 + (seed % 3) * 2)); });
    if ('deviceMemory' in navigator) def(Navigator.prototype, 'deviceMemory', function () { return 8; });

    /* Aggressiv: zusaetzlich Grafikkarte, Bildschirm und Sprachen verschleiern */
    if (mode === 0) {
      var gp = WebGLRenderingContext.prototype.getParameter;
      WebGLRenderingContext.prototype.getParameter = function (p) {
        if (p === 37445) return 'Crust'; if (p === 37446) return 'Crust Shields';
        return gp.apply(this, arguments);
      };
      if (window.WebGL2RenderingContext) {
        var gp2 = WebGL2RenderingContext.prototype.getParameter;
        WebGL2RenderingContext.prototype.getParameter = function (p) {
          if (p === 37445) return 'Crust'; if (p === 37446) return 'Crust Shields';
          return gp2.apply(this, arguments);
        };
      }
      var rs = function (n) { return Math.round(n / 100) * 100; };
      def(Screen.prototype, 'width', function () { return rs(screen.availWidth); });
      def(Screen.prototype, 'height', function () { return rs(screen.availHeight); });
      def(Navigator.prototype, 'languages', function () { return Object.freeze([navigator.language || 'en-US']); });
      def(Navigator.prototype, 'plugins', function () { return []; });
    }
  } catch (e) { /* nie die Seite kaputt machen */ }
})();
