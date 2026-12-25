// WhatsNow window strip, maintained by @benedictusrey.
// The account windows have no Windows frame. This draws the thin strip that
// replaces it: the window title, a drag area and Minimize, Maximize, Close.
// Rust (titlebar.rs) owns every window action and tells the strip what to show.
(function () {
  "use strict";
  if (window.location.origin !== "https://web.whatsapp.com") return;
  if (window.top !== window || window.__whatsnowTitlebar) return;

  var SVG_NS = "http://www.w3.org/2000/svg";
  var ICONS = {
    minimize: "M2 6.5h8",
    maximize: "M2.6 2h6.8a.6.6 0 0 1 .6.6v6.8a.6.6 0 0 1-.6.6H2.6a.6.6 0 0 1-.6-.6V2.6a.6.6 0 0 1 .6-.6Z",
    restore:
      "M2.6 3.5h5.3a.6.6 0 0 1 .6.6v5.3a.6.6 0 0 1-.6.6H2.6a.6.6 0 0 1-.6-.6V4.1a.6.6 0 0 1 .6-.6Z" +
      "M4 3.5V2.3a.3.3 0 0 1 .3-.3h5.4a.3.3 0 0 1 .3.3v5.4a.3.3 0 0 1-.3.3H8.5",
    close: "M2.5 2.5l7 7M9.5 2.5l-7 7",
  };

  // WhatsApp's own colour tokens, which the WhatsNow themes also set, so the
  // strip always matches the navigation rail below it.
  var CSS =
    // Windows calls the drag area `app-region`; double-click and the system menu
    // come with it.
    "#whatsnow-titlebar{position:fixed;inset:0 0 auto;z-index:2147483647;height:32px;" +
    "display:flex;align-items:center;box-sizing:border-box;margin:0;user-select:none;" +
    "app-region:drag;-webkit-app-region:drag;color-scheme:light dark;" +
    "background:var(--WDS-surface-emphasized,light-dark(#f7f5f3,#1d1f1f));" +
    "color:var(--WDS-content-deemphasized,light-dark(rgba(0,0,0,.6),rgba(255,255,255,.6)));" +
    "font:400 12px/32px 'Segoe UI Variable Text','Segoe UI',system-ui,sans-serif}" +
    "#whatsnow-titlebar span{flex:1;min-width:0;padding:0 14px;overflow:hidden;" +
    "text-overflow:ellipsis;white-space:nowrap}" +
    "#whatsnow-titlebar button{app-region:no-drag;-webkit-app-region:no-drag;flex:none;" +
    "display:grid;place-items:center;width:44px;height:32px;margin:0;padding:0;border:0;" +
    "border-radius:0;outline:0;background:transparent;color:inherit;cursor:default}" +
    "#whatsnow-titlebar button:hover{color:var(--WDS-content-default,light-dark(#0a0a0a,#fafafa));" +
    "background:var(--WDS-surface-highlight,rgba(128,128,128,.18))}" +
    "#whatsnow-titlebar button:active{background:var(--WDS-surface-pressed,rgba(128,128,128,.3))}" +
    "#whatsnow-titlebar button[data-action=close]:hover{background:#e11d48;color:#fff}" +
    "#whatsnow-titlebar button[data-action=close]:active{background:#be123c;color:#fff}" +
    "#whatsnow-titlebar svg{width:12px;height:12px;fill:none;stroke:currentColor;" +
    "stroke-width:1.2;stroke-linecap:round;stroke-linejoin:round;pointer-events:none}" +
    // WhatsApp fills the window with #app; give the strip its own row.
    "#app{top:32px!important;height:calc(100% - 32px)!important}" +
    "#app:fullscreen{top:0!important;height:100%!important}" +
    // Dialogs and the photo viewer are fixed to the top of the window. These two
    // classes are WhatsApp's generated names for `position:fixed` and `top:0`.
    // shortcut: if WhatsApp renames them, those layers start under the strip
    // until the names are updated here.
    ".xixxii4.x13vifvy{top:32px!important;max-height:calc(100% - 32px)!important}";

  var state = { title: "", maximized: false };
  var bar = null;
  var title = null;
  var toggle = null;

  function act(action) {
    var tauri = window.__TAURI__;
    if (tauri && tauri.core) {
      tauri.core.invoke("window_control", { action: action }).catch(function () {});
    }
  }

  function makeButton(action) {
    var button = document.createElement("button");
    var svg = document.createElementNS(SVG_NS, "svg");
    button.type = "button";
    // Like Windows' own caption buttons: not a stop on WhatsApp's Tab order.
    button.tabIndex = -1;
    button.setAttribute("data-action", action);
    svg.setAttribute("viewBox", "0 0 12 12");
    svg.setAttribute("aria-hidden", "true");
    svg.appendChild(document.createElementNS(SVG_NS, "path"));
    button.appendChild(svg);
    button.addEventListener("mousedown", function (event) {
      event.preventDefault(); // keep the cursor in the message box
    });
    button.addEventListener("click", function (event) {
      event.stopPropagation();
      act(action);
    });
    return button;
  }

  function label(button, text, icon) {
    button.title = text;
    button.setAttribute("aria-label", text);
    button.querySelector("path").setAttribute("d", ICONS[icon]);
  }

  function render() {
    if (!bar) return;
    title.textContent = state.title;
    label(
      toggle,
      state.maximized ? "Restore window" : "Maximize window",
      state.maximized ? "restore" : "maximize"
    );
  }

  function mount() {
    if (!document.documentElement) return;
    if (!bar) {
      bar = document.createElement("div");
      bar.id = "whatsnow-titlebar";
      title = document.createElement("span");
      var minimize = makeButton("minimize");
      toggle = makeButton("toggle_maximize");
      var close = makeButton("close");
      label(minimize, "Minimize", "minimize");
      label(close, "Close", "close");
      bar.append(title, minimize, toggle, close);
      render();
    }
    if (bar.parentNode !== document.documentElement) document.documentElement.appendChild(bar);
  }

  var sheet = new CSSStyleSheet();
  sheet.replaceSync(CSS);
  document.adoptedStyleSheets = document.adoptedStyleSheets.concat(sheet);
  mount();
  // Covers both a script that runs before <html> exists and a page that
  // replaces its own root. `document` plus direct children only, so it is idle.
  var observer = new MutationObserver(function () {
    mount();
    if (document.documentElement) observer.observe(document.documentElement, { childList: true });
  });
  observer.observe(document, { childList: true });
  if (document.documentElement) observer.observe(document.documentElement, { childList: true });

  window.__whatsnowTitlebar = Object.freeze({
    update: function (next) {
      state = next;
      render();
    },
  });
})();
