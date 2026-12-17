/*
 * The ONE shared renderer for all five theme prototypes (Module A).
 * Themes differ only by token JSON; there is no per-theme business logic.
 *
 * Safety: tokens are parsed as JSON data, validated by the Module B
 * validator, and applied only as CSS custom properties built from validated
 * numbers/enums/hex colors. All text is inserted with textContent — this
 * file never assigns HTML strings, evaluates code, fetches, or polls.
 * Prototype only: mock data, does not replace the panel UI.
 */
"use strict";

(() => {
  const FONT_STACKS = {
    "system-sans": "system-ui, -apple-system, 'Segoe UI', Roboto, sans-serif",
    "system-serif": "Georgia, 'Times New Roman', serif",
    "ui-monospace": "ui-monospace, SFMono-Regular, Menlo, Consolas, monospace",
    "rounded-sans": "'Segoe UI Rounded', system-ui, -apple-system, sans-serif",
  };
  const DENSITY_FACTOR = { compact: 0.75, comfortable: 1, spacious: 1.35 };
  const root = document.getElementById("app");

  function el(tag, text, className) {
    const node = document.createElement(tag);
    if (text != null) node.textContent = text;
    if (className) node.className = className;
    return node;
  }

  function shadowCss(s) {
    const n = parseInt(s.color.slice(1), 16);
    const rgb = `${(n >> 16) & 255}, ${(n >> 8) & 255}, ${n & 255}`;
    return `${s.xPx}px ${s.yPx}px ${s.blurPx}px ${s.spreadPx}px rgba(${rgb}, ${s.alpha})`;
  }

  function applyTokens(variant) {
    const c = variant.colors;
    const vars = {
      "--bg": c.bg, "--surface": c.surface, "--surface-muted": c.surfaceMuted,
      "--text": c.text, "--muted": c.muted, "--accent": c.accent,
      "--on-accent": c.onAccent, "--border": c.border, "--success": c.success,
      "--warning": c.warning, "--danger": c.danger, "--focus": c.focus,
      "--font": FONT_STACKS[variant.typography.fontFamily],
      "--font-size": `${variant.typography.fontSizeBasePx}px`,
      "--line-height": String(variant.typography.lineHeight),
      "--heading-weight": String(variant.typography.headingWeight),
      "--body-weight": String(variant.typography.bodyWeight),
      "--letter-spacing": `${variant.typography.letterSpacingEm}em`,
      "--space": `${variant.spacing.unitPx * DENSITY_FACTOR[variant.density]}px`,
      "--radius-sm": `${variant.radius.sm}px`,
      "--radius-md": `${variant.radius.md}px`,
      "--radius-lg": `${variant.radius.lg}px`,
      "--shadow-sm": shadowCss(variant.shadows.sm),
      "--shadow-md": shadowCss(variant.shadows.md),
      "--duration": `${variant.animation.durationMs}ms`,
      "--easing": variant.animation.easing,
    };
    for (const [name, value] of Object.entries(vars)) {
      document.documentElement.style.setProperty(name, value);
    }
  }

  function contrastTable(variant) {
    const c = variant.colors;
    const pairs = [
      ["text / bg", c.text, c.bg, 4.5], ["text / surface", c.text, c.surface, 4.5],
      ["muted / bg", c.muted, c.bg, 4.5], ["muted / surface", c.muted, c.surface, 4.5],
      ["onAccent / accent", c.onAccent, c.accent, 4.5], ["accent / bg", c.accent, c.bg, 4.5],
      ["focus / bg", c.focus, c.bg, 3],
    ];
    const table = el("table", null, "contrast");
    const head = el("tr");
    for (const h of ["Pair", "Ratio", "Minimum", "Result"]) head.append(el("th", h));
    table.append(head);
    for (const [label, fg, bg, min] of pairs) {
      const ratio = window.GGThemeValidator.contrastRatio(fg, bg);
      const row = el("tr");
      row.append(el("td", label), el("td", `${ratio.toFixed(2)}:1`), el("td", `${min}:1`),
        el("td", ratio >= min ? "PASS" : "FAIL", ratio >= min ? "pass" : "fail"));
      table.append(row);
    }
    return table;
  }

  function render(theme, variantName) {
    const variant = theme.variants[variantName];
    applyTokens(variant);
    document.documentElement.lang = "en";
    document.title = `${theme.meta.displayName} — Grandgetta theme prototype`;
    const api = window.GGMockApi;
    const main = el("main");

    main.append(el("p",
      "PROTOTYPE — mock data only. Independent design-token exploration; " +
      "this does not replace the panel UI (DLN Liquid Circle remains the target panel UI once adopted).",
      "banner"));

    const header = el("header", null, "top");
    const titleBox = el("div");
    titleBox.append(el("h1", `Grandgetta · ${theme.meta.displayName}`),
      el("p", theme.meta.description || "", "muted"));
    const health = el("span", api.health.ok ? "Core available (mock)" : "Core unavailable (mock)", "pill");
    health.dataset.state = api.health.ok ? "healthy" : "unavailable";
    const toggle = el("button", variantName === "light" ? "Switch to dark" : "Switch to light");
    toggle.type = "button";
    toggle.setAttribute("aria-label", `Switch theme variant, current ${variantName}`);
    toggle.addEventListener("click", () => render(theme, variantName === "light" ? "dark" : "light"));
    header.append(titleBox, health, toggle);
    main.append(header);

    const togglesOn = Object.values(api.toggles).filter((v) => v === true).length;
    const togglesTotal = Object.values(api.toggles).filter((v) => typeof v === "boolean").length;
    const countries = new Set(api.configs15.configs.map((c) => c.country)).size;
    const cards = el("div", null, "cards");
    for (const [label, value] of [
      ["Routes (mock)", String(api.configs15.configs.length)],
      ["Countries (mock)", String(countries)],
      ["Toggles on (mock)", `${togglesOn} / ${togglesTotal}`],
      ["RSS (mock)", `${api.system.rss_mb} MB`],
      ["Load 1m (mock)", String(api.system.load1)],
      ["Version (mock)", api.system.version],
    ]) {
      const card = el("div", null, "card");
      card.append(el("div", value, "value"), el("div", label, "label"));
      cards.append(card);
    }
    main.append(cards);

    // Routes component: search + protocol filter over mock configs15.
    const routesSection = el("section", null, "panel");
    routesSection.append(el("h2", "Routes (mock /api/configs15)"));
    const filters = el("div", null, "filters");
    const search = el("input");
    search.type = "search";
    search.placeholder = "Search city, country, role…";
    search.setAttribute("aria-label", "Search routes");
    const protocol = el("select");
    protocol.setAttribute("aria-label", "Filter by protocol");
    protocol.append(new Option("All protocols", ""));
    for (const p of [...new Set(api.configs15.configs.map((c) => c.protocol))].sort()) {
      protocol.append(new Option(p.toUpperCase(), p));
    }
    filters.append(search, protocol);
    const status = el("p", "", "muted");
    status.setAttribute("role", "status");
    const list = el("ul", null, "routes");
    function renderRoutes() {
      const q = search.value.trim().toLowerCase();
      const visible = api.configs15.configs.filter((c) =>
        (!protocol.value || protocol.value === c.protocol) &&
        [c.name_fa, c.city, c.country, c.role, c.protocol].join(" ").toLowerCase().includes(q));
      list.replaceChildren(...visible.map((c) => {
        const row = el("li", null, "route");
        const details = el("details");
        details.append(el("summary", "Details"));
        const dl = el("dl");
        for (const [k, v] of [["Country", c.country], ["City", c.city],
          ["Protocol", c.protocol.toUpperCase()], ["Transport", c.transport.toUpperCase()],
          ["Role", c.role], ["Security", c.security.toUpperCase()],
          ["Port", String(c.port)], ["Id", c.id]]) {
          const cell = el("div");
          cell.append(el("dt", k), el("dd", v));
          dl.append(cell);
        }
        details.append(dl);
        row.append(el("span", `${c.name_fa} · ${c.city}`, "name"),
          el("span", `${c.protocol} / ${c.transport}`.toUpperCase(), "tag"),
          el("span", c.role, "tag"), details);
        return row;
      }));
      status.textContent = `Showing ${visible.length} of ${api.configs15.configs.length} mock routes.`;
    }
    search.addEventListener("input", renderRoutes);
    protocol.addEventListener("change", renderRoutes);
    renderRoutes();
    routesSection.append(filters, status, list);
    main.append(routesSection);

    // Login component: shape documented, deliberately inert in prototype.
    const loginSection = el("section", null, "panel");
    loginSection.append(el("h2", "Panel login (prototype, disabled)"),
      el("p", "Real flow: POST /api/login {token} → {session_token}, then " +
        "Authorization: Bearer <session>. This mock form sends nothing and stores nothing.", "muted"));
    const form = el("form", null, "login");
    const tokenInput = el("input");
    tokenInput.type = "password";
    tokenInput.placeholder = "Panel token";
    tokenInput.disabled = true;
    tokenInput.setAttribute("aria-label", "Panel token (disabled in prototype)");
    const loginButton = el("button", "Log in (mock)", "primary");
    loginButton.type = "submit";
    loginButton.disabled = true;
    form.append(tokenInput, loginButton);
    form.addEventListener("submit", (event) => event.preventDefault());
    loginSection.append(form);
    main.append(loginSection);

    const a11y = el("section", null, "panel");
    a11y.append(el("h2", `Contrast — ${variantName} variant (computed)`), contrastTable(variant),
      el("p", "Focus is always visible (:focus-visible outline in the focus token); " +
        "prefers-reduced-motion disables transitions in base.css.", "muted"));
    main.append(a11y);

    main.append(el("footer",
      "Grandgetta modular UX prototype (Module A). Shared renderer + token JSON only; mock data. Not production UI."));
    root.replaceChildren(main);
  }

  const embedded = document.querySelector('script[type="application/json"][data-theme-tokens]');
  if (!embedded) {
    root.textContent = "Prototype error: embedded theme tokens not found.";
    return;
  }
  const result = window.GGThemeValidator.validateTheme(embedded.textContent);
  if (!result.ok) {
    root.textContent = "Prototype error: theme tokens failed validation: " +
      result.errors.map((e) => `${e.path} ${e.code}`).join("; ");
    return;
  }
  render(result.theme, result.theme.defaultVariant);
})();
