"use strict";
/* Grandgetta seller core UI (v27 design). Resellers, groups,
   per-user limits, connection report, audit log. Enforcement
   badges are honest: speed is stored-only (engines have no
   per-user rate limit), device/IP caps act at subscription
   delivery (+ access log when configured). */
(function () {
  const slot = document.getElementById("seller-slot");
  if (!slot) return;
  let S = null; // /api/seller state
  const PERM_FA = {
    users: "دیدن کاربران", users_create: "ساخت کاربر",
    users_edit: "ویرایش/غیرفعال کاربر", users_delete: "حذف کاربر",
    users_sub_link: "لینک اشتراک", groups: "دیدن گروه‌ها",
    groups_edit: "ویرایش گروه‌ها", connections: "گزارش اتصال",
    audit: "لاگ حسابرسی", settings: "تنظیمات", routes: "مسیرها",
    ads: "تبلیغات", proxy: "پروکسی", vpngate: "آی‌پی خانگی",
    bridge: "خروجی/نجات",
  };
  async function sapi(path, body) {
    const opt = body === undefined ? {} : {
      method: "POST", headers: { "Content-Type": "application/json" },
      body: JSON.stringify(body),
    };
    const r = await GGSession.request(path, opt, "توکن پنل را وارد کنید");
    const data = await r.json().catch(() => ({}));
    if (!r.ok) throw new Error(data.error || ("خطا (" + r.status + ")"));
    return data;
  }
  const field = (label, inner) =>
    '<div class="field"><label>' + esc(label) + "</label>" + inner + "</div>";
  const numIn = (id, val, step) =>
    '<input id="' + id + '" type="number" min="0" step="' + (step || "any") +
    '" value="' + esc(val ?? 0) + '" dir="ltr">';
  const check = (id, label, on) =>
    '<label class="chip" style="cursor:pointer"><input type="checkbox" id="' +
    id + '"' + (on ? " checked" : "") + "> " + esc(label) + "</label>";
  const val = (id) => document.getElementById(id)?.value ?? "";
  const num = (id) => Number(val(id)) || 0;
  const on = (id) => !!document.getElementById(id)?.checked;
  const minsToTime = (m) => m == null || m < 0 ? "" :
    String(Math.floor(m / 60)).padStart(2, "0") + ":" +
    String(m % 60).padStart(2, "0");
  const timeToMins = (t) => {
    if (!t) return -1;
    const [h, m] = t.split(":").map(Number);
    return (h || 0) * 60 + (m || 0);
  };
  function limitsForm(prefix, l) {
    l = l || {};
    return '<div class="form-grid">' +
      field("حداکثر آی‌پی همزمان (۰=نامحدود)", numIn(prefix + "-ips", l.max_ips, "1")) +
      field("حداکثر دستگاه/HWID (۰=نامحدود)", numIn(prefix + "-devs", l.max_devices, "1")) +
      field("سقف روزانه (گیگ، ۰=نامحدود)", numIn(prefix + "-daily", l.daily_cap_gb)) +
      field("ضریب مصرف (مثلاً ۲)", numIn(prefix + "-mult", l.multiplier ?? 1)) +
      field("سرعت آپلود Mbps (فقط ذخیره)", numIn(prefix + "-up", l.speed_up_mbps)) +
      field("سرعت دانلود Mbps (فقط ذخیره)", numIn(prefix + "-down", l.speed_down_mbps)) +
      field("شروع بازه مجاز", '<input id="' + prefix + '-wstart" type="time" dir="ltr" value="' + minsToTime(l.window_start_min) + '">') +
      field("پایان بازه مجاز", '<input id="' + prefix + '-wend" type="time" dir="ltr" value="' + minsToTime(l.window_end_min) + '">') +
      field("اینباندهای مجاز (با ویرگول، خالی=همه)",
        '<input id="' + prefix + '-inbounds" dir="ltr" placeholder="grandgetta-vless" value="' +
        esc((l.inbounds || []).join(",")) + '">') +
      "</div>" +
      '<div style="display:flex;gap:8px;flex-wrap:wrap;margin-top:12px">' +
      check(prefix + "-torrent", "بستن تورنت", l.torrent_block) +
      check(prefix + "-adblock", "مسدودسازی تبلیغات", l.ad_block) +
      "</div>" +
      '<p class="card-sub" style="margin-top:10px">سرعت: Xray و sing-box محدودیت سرعت هر کاربر ندارند؛ عدد فقط ذخیره می‌شود و اعمال نمی‌شود. ' +
      "دستگاه/آی‌پی هنگام تحویل اشتراک اعمال می‌شود. بقیه در موتور اعمال می‌شوند.</p>";
  }
  function readLimits(prefix) {
    return {
      max_ips: num(prefix + "-ips"), max_devices: num(prefix + "-devs"),
      daily_cap_gb: num(prefix + "-daily"),
      multiplier: num(prefix + "-mult") || 1,
      speed_up_mbps: num(prefix + "-up"),
      speed_down_mbps: num(prefix + "-down"),
      window_start_min: timeToMins(val(prefix + "-wstart")),
      window_end_min: timeToMins(val(prefix + "-wend")),
      inbounds: val(prefix + "-inbounds").split(",")
        .map((t) => t.trim()).filter(Boolean),
      torrent_block: on(prefix + "-torrent"),
      ad_block: on(prefix + "-adblock"),
    };
  }
  function permChecks(prefix, selected) {
    return '<div style="display:flex;gap:8px;flex-wrap:wrap">' +
      (S.sections || []).map((p) =>
        check(prefix + "-perm-" + p, PERM_FA[p] || p,
              (selected || []).includes(p))).join("") + "</div>";
  }
  const readPerms = (prefix) => (S.sections || [])
    .filter((p) => on(prefix + "-perm-" + p));

  function render() {
    if (!S) { slot.innerHTML = '<div class="card slot-note">در حال بارگذاری…</div>'; return; }
    const owner = S.actor && S.actor.owner;
    if (!S.enabled) {
      slot.innerHTML = '<div class="card"><h3>بخش فروش خاموش است</h3>' +
        '<p class="card-sub">با روشن‌کردن، می‌توانی نماینده بسازی؛ هر نماینده فقط کاربران خودش را می‌بیند و سقف کاربر/حجم دارد. خاموش‌کردن، نماینده‌ها را قفل می‌کند و داده‌ای پاک نمی‌شود.</p>' +
        (owner
          ? '<button class="btn btn-primary" id="seller-enable">روشن‌کردن بخش فروش</button>'
          : '<span class="pill warn">فقط مدیر اصلی می‌تواند روشن کند</span>') +
        "</div>";
      document.getElementById("seller-enable")?.addEventListener("click",
        async () => {
          try { await sapi("/api/seller/enable", { enabled: true }); await load(); }
          catch (e) { toast(e.message, true); }
        });
      return;
    }
    const tz = S.tz_offset_min;
    // minmax(0,1fr): wide tables scroll inside .table-wrap instead
    // of forcing the whole page wider than a phone viewport.
    let html = '<div class="stack" style="grid-template-columns:minmax(0,1fr)">';
    // Status + timezone
    html += '<div class="card"><h3>وضعیت</h3><p class="card-sub">' +
      (owner ? "مدیر اصلی هستی." :
        "نمایندهٔ «" + esc(S.actor.name) + "» هستی؛ فقط کاربران خودت را می‌بینی.") +
      " بازهٔ زمانی و سقف روزانه با ساعت پنل حساب می‌شود.</p>" +
      '<div style="display:flex;gap:10px;flex-wrap:wrap;align-items:end">' +
      field("اختلاف ساعت پنل با UTC (دقیقه؛ تهران ۲۱۰)",
        numIn("seller-tz", tz, "1")) +
      (owner ? '<button class="btn btn-ghost" id="seller-tz-save">ذخیرهٔ ساعت</button>' +
        '<button class="btn btn-danger" id="seller-disable">خاموش‌کردن بخش فروش</button>' : "") +
      "</div></div>";
    // Own caps (reseller)
    if (!owner && S.own) {
      html += '<div class="card"><h3>سقف‌های تو</h3><div class="hero-chips">' +
        '<span class="chip">کاربران <b class="num">' + faNum(S.own.users_count) +
        (S.own.max_users ? " / " + faNum(S.own.max_users) : "") + "</b></span>" +
        '<span class="chip">حجم تخصیص‌یافته <b class="num">' +
        faNum(S.own.allocated_gb) +
        (S.own.max_volume_gb ? " / " + faNum(S.own.max_volume_gb) : "") +
        " گیگ</b></span></div></div>";
    }
    // Resellers (owner)
    if (owner) {
      html += '<div class="card"><h3>نماینده‌ها</h3>' +
        '<p class="card-sub">هر نماینده با نام کاربری و رمز خودش وارد می‌شود و فقط کاربران خودش را می‌بیند.</p>' +
        '<div class="table-wrap"><table><thead><tr><th>نام</th><th>کاربران</th>' +
        "<th>حجم تخصیص/سقف</th><th>وضعیت</th><th>عملیات</th></tr></thead><tbody>" +
        (S.resellers || []).map((r) =>
          "<tr><td><b>" + esc(r.name) + '</b></td><td class="num">' +
          faNum(r.users_count) + (r.max_users ? " / " + faNum(r.max_users) : "") +
          '</td><td class="num">' + faNum(r.allocated_gb) +
          (r.max_volume_gb ? " / " + faNum(r.max_volume_gb) : "") + " گیگ</td><td>" +
          (r.disabled ? '<span class="pill err">غیرفعال</span>'
                      : '<span class="pill ok">فعال</span>') +
          '</td><td><div class="row-actions">' +
          '<button class="btn btn-ghost btn-sm" data-reseller-toggle="' + esc(r.name) +
          '" data-disabled="' + (r.disabled ? "0" : "1") + '">' +
          (r.disabled ? "فعال‌سازی" : "غیرفعال‌سازی") + "</button>" +
          '<button class="btn btn-danger btn-sm" data-reseller-delete="' +
          esc(r.name) + '">حذف</button></div></td></tr>').join("") +
        "</tbody></table></div>" +
        ((S.resellers || []).length ? "" :
          '<div class="empty">هنوز نماینده‌ای ساخته نشده است.</div>') +
        '<h3 style="margin-top:20px">نمایندهٔ جدید</h3><div class="form-grid">' +
        field("نام کاربری", '<input id="rs-name" dir="ltr" autocomplete="off">') +
        field("رمز (حداقل ۸ حرف)",
          '<input id="rs-pass" type="password" dir="ltr" autocomplete="new-password">') +
        field("سقف تعداد کاربر (۰=نامحدود)", numIn("rs-max-users", 0, "1")) +
        field("سقف حجم تخصیصی گیگ (۰=نامحدود)", numIn("rs-max-vol", 0)) +
        "</div><p class=\"card-sub\" style=\"margin-top:12px\">دسترسی به بخش‌ها:</p>" +
        permChecks("rs", ["users", "users_create", "users_edit",
          "users_delete", "users_sub_link", "groups", "connections"]) +
        '<div style="margin-top:14px"><button class="btn btn-primary" id="rs-create">ساخت نماینده</button></div></div>';
    }
    // Groups
    html += '<div class="card"><h3>گروه‌های کاربری</h3>' +
      '<p class="card-sub">پیش‌فرض گروه هنگام ساخت کاربر اعمال می‌شود؛ مقدار صریح کاربر برنده است.</p>' +
      '<div class="table-wrap"><table><thead><tr><th>نام</th><th>سازنده</th>' +
      "<th>حجم/روز پیش‌فرض</th><th>عملیات</th></tr></thead><tbody>" +
      (S.groups || []).map((g) =>
        "<tr><td><b>" + esc(g.name) + "</b></td><td>" +
        esc(g.owner_id || "مدیر اصلی") + '</td><td class="num">' +
        faNum(g.defaults?.volume_gb ?? 0) + " گیگ / " +
        faNum(g.defaults?.days ?? 0) + ' روز</td><td><div class="row-actions">' +
        '<button class="btn btn-danger btn-sm" data-group-delete="' +
        esc(g.name) + '">حذف</button></div></td></tr>').join("") +
      "</tbody></table></div>" +
      ((S.groups || []).length ? "" :
        '<div class="empty">هنوز گروهی ساخته نشده است.</div>') +
      '<h3 style="margin-top:20px">گروه جدید</h3><div class="form-grid">' +
      field("نام گروه", '<input id="gr-name" autocomplete="off">') +
      field("حجم پیش‌فرض (گیگ)", numIn("gr-vol", 50)) +
      field("روز پیش‌فرض", numIn("gr-days", 30, "1")) + "</div>" +
      limitsForm("gr", {}) +
      '<div style="margin-top:14px"><button class="btn btn-primary" id="gr-create">ساخت گروه</button></div></div>';
    // Per-user limits editor
    html += '<div class="card"><h3>محدودیت هر کاربر</h3>' +
      '<p class="card-sub">کاربر را انتخاب کن و محدودیتش را عوض کن. مسدودکردن، کاربر را از موتور حذف می‌کند.</p>' +
      '<div class="form-grid">' +
      field("کاربر", '<select id="lu-user">' +
        (state.users || []).map((u) =>
          '<option value="' + esc(u.name) + '">' + esc(u.name) +
          (u.owner_id ? " (" + esc(u.owner_id) + ")" : "") + "</option>").join("") +
        "</select>") +
      field("حجم (گیگ)", numIn("lu-vol", 0)) +
      field("روز (از امروز)", numIn("lu-days", 0, "1")) +
      field("گروه", '<select id="lu-group"><option value="">بدون گروه</option>' +
        (S.groups || []).map((g) =>
          '<option value="' + esc(g.name) + '">' + esc(g.name) + "</option>").join("") +
        "</select>") + "</div>" +
      '<div id="lu-limits"></div>' +
      '<div style="display:flex;gap:8px;flex-wrap:wrap;margin-top:12px">' +
      check("lu-blocked", "مسدود (حذف از موتور)", false) +
      check("lu-reset", "صفرکردن مصرف", false) + "</div>" +
      '<div style="margin-top:14px"><button class="btn btn-primary" id="lu-save">ذخیرهٔ محدودیت</button></div></div>';
    // Connections + audit slots (filled async)
    html += '<div class="card"><h3>گزارش اتصال</h3>' +
      '<p class="card-sub">آی‌پی و دستگاه‌هایی که اشتراک را گرفته‌اند (و با لاگ دسترسی Xray، آی‌پی‌های واقعی اتصال). مقصدها هرگز ذخیره نمی‌شوند.</p>' +
      '<div id="seller-connections"><div class="empty">در حال بارگذاری…</div></div></div>';
    html += '<div class="card"><h3>لاگ حسابرسی</h3>' +
      '<div id="seller-audit"><div class="empty">در حال بارگذاری…</div></div></div>';
    html += "</div>";
    slot.innerHTML = html;
    bind(owner);
    fillUserLimits();
    loadConnections();
    loadAudit();
  }
  function fillUserLimits() {
    const sel = document.getElementById("lu-user");
    const box = document.getElementById("lu-limits");
    if (!sel || !box) return;
    const u = (state.users || []).find((x) => x.name === sel.value);
    box.innerHTML = limitsForm("lu", u?.limits || {});
    const vol = document.getElementById("lu-vol");
    if (vol && u) vol.value = u.volume_gb ?? 0;
    const grp = document.getElementById("lu-group");
    if (grp && u) grp.value = u.group || "";
    const blk = document.getElementById("lu-blocked");
    if (blk && u) blk.checked = !!u.blocked;
  }
  async function loadConnections() {
    const box = document.getElementById("seller-connections");
    if (!box) return;
    try {
      const r = await sapi("/api/seller/connections");
      if (!r.report?.length) {
        box.innerHTML = '<div class="empty">هنوز اتصالی ثبت نشده است.</div>';
        return;
      }
      box.innerHTML = r.report.map((row) =>
        "<h4>" + esc(row.name) + '</h4><div class="table-wrap"><table>' +
        "<thead><tr><th>آی‌پی</th><th>دستگاه/HWID</th><th>اولین</th><th>آخرین</th>" +
        "<th>وضعیت</th><th>عملیات</th></tr></thead><tbody>" +
        row.connections.map((c) =>
          '<tr><td class="num" dir="ltr">' + esc(c.ip || "—") +
          '</td><td dir="ltr">' + esc(c.device || c.hwid || "—") +
          '</td><td class="num">' +
          (c.first ? new Date(c.first * 1000).toLocaleString("fa-IR") : "—") +
          '</td><td class="num">' +
          (c.last ? new Date(c.last * 1000).toLocaleString("fa-IR") : "—") +
          "</td><td>" + (c.blocked
            ? '<span class="pill err">مسدود</span>'
            : '<span class="pill ok">مجاز</span>') +
          '</td><td><div class="row-actions">' +
          '<button class="btn btn-ghost btn-sm" data-conn-block="' + esc(row.name) +
          '" data-ip="' + esc(c.ip || "") + '" data-hwid="' + esc(c.hwid || "") +
          '" data-blocked="' + (c.blocked ? "0" : "1") + '">' +
          (c.blocked ? "رفع مسدودی" : "مسدودکردن") + "</button></div></td></tr>"
        ).join("") + "</tbody></table></div>" +
        '<button class="btn btn-ghost btn-sm" data-conn-reset="' + esc(row.name) +
        '">ریست دستگاه‌ها و آی‌پی‌ها</button>').join("");
    } catch (e) {
      box.innerHTML = '<div class="empty">' + esc(e.message) + "</div>";
    }
  }
  async function loadAudit() {
    const box = document.getElementById("seller-audit");
    if (!box) return;
    try {
      const r = await sapi("/api/seller/audit");
      if (!r.audit?.length) {
        box.innerHTML = '<div class="empty">هنوز رویدادی ثبت نشده است.</div>';
        return;
      }
      box.innerHTML = '<div class="table-wrap"><table><thead><tr><th>زمان</th>' +
        "<th>انجام‌دهنده</th><th>عمل</th><th>هدف</th><th>جزئیات</th></tr></thead><tbody>" +
        r.audit.slice(0, 100).map((a) =>
          '<tr><td class="num">' +
          new Date(a.ts * 1000).toLocaleString("fa-IR") + "</td><td>" +
          esc(a.actor) + '</td><td dir="ltr">' + esc(a.action) + "</td><td>" +
          esc(a.target) + "</td><td>" + esc(a.detail) + "</td></tr>").join("") +
        "</tbody></table></div>";
    } catch (e) {
      box.innerHTML = '<div class="empty">' + esc(e.message) + "</div>";
    }
  }
  function bind(owner) {
    const act = async (fn, msg) => {
      try { await fn(); if (msg) toast(msg); await load(); }
      catch (e) { toast(e.message, true); }
    };
    document.getElementById("seller-disable")?.addEventListener("click", () =>
      act(() => sapi("/api/seller/enable", { enabled: false }),
          "بخش فروش خاموش شد."));
    document.getElementById("seller-tz-save")?.addEventListener("click", () =>
      act(() => sapi("/api/seller/timezone",
                     { tz_offset_min: num("seller-tz") }), "ساعت پنل ذخیره شد."));
    document.getElementById("rs-create")?.addEventListener("click", () =>
      act(() => sapi("/api/seller/resellers", {
        name: val("rs-name").trim(), password: val("rs-pass"),
        max_users: num("rs-max-users"), max_volume_gb: num("rs-max-vol"),
        permissions: readPerms("rs"),
      }), "نماینده ساخته شد."));
    document.getElementById("gr-create")?.addEventListener("click", () =>
      act(() => sapi("/api/seller/groups", {
        name: val("gr-name").trim(),
        defaults: { volume_gb: num("gr-vol"), days: num("gr-days"),
                    limits: readLimits("gr") },
      }), "گروه ساخته شد."));
    document.getElementById("lu-user")?.addEventListener("change", fillUserLimits);
    document.getElementById("lu-save")?.addEventListener("click", () =>
      act(async () => {
        const body = {
          name: val("lu-user"), volume_gb: num("lu-vol"),
          group: val("lu-group"),
          limits: readLimits("lu"), blocked: on("lu-blocked"),
          reset_usage: on("lu-reset"),
        };
        // Days only when set: 0 would silently make expiry unlimited.
        if (num("lu-days") > 0) body.days = num("lu-days");
        await sapi("/api/users/update", body);
        await loadUsers(); renderAll();
      }, "محدودیت کاربر ذخیره شد."));
    slot.querySelectorAll("[data-reseller-toggle]").forEach((b) =>
      b.addEventListener("click", () => act(() =>
        sapi("/api/seller/resellers/update",
             { name: b.dataset.resellerToggle,
               disabled: b.dataset.disabled === "1" }))));
    slot.querySelectorAll("[data-reseller-delete]").forEach((b) =>
      b.addEventListener("click", () => {
        if (confirm("نمایندهٔ «" + b.dataset.resellerDelete + "» حذف شود؟ کاربرانش برای مدیر اصلی می‌مانند."))
          act(() => sapi("/api/seller/resellers/delete",
                         { name: b.dataset.resellerDelete }), "نماینده حذف شد.");
      }));
    slot.querySelectorAll("[data-group-delete]").forEach((b) =>
      b.addEventListener("click", () => {
        if (confirm("گروه «" + b.dataset.groupDelete + "» حذف شود؟"))
          act(() => sapi("/api/seller/groups/delete",
                         { name: b.dataset.groupDelete }), "گروه حذف شد.");
      }));
    void owner;
  }
  slot.addEventListener("click", async (e) => {
    const blk = e.target.closest("[data-conn-block]");
    const rst = e.target.closest("[data-conn-reset]");
    try {
      if (blk) await sapi("/api/seller/connections/block", {
        name: blk.dataset.connBlock, ip: blk.dataset.ip,
        hwid: blk.dataset.hwid, blocked: blk.dataset.blocked === "1",
      });
      else if (rst) {
        await sapi("/api/seller/connections/reset",
                   { name: rst.dataset.connReset });
        toast("دستگاه‌ها ریست شدند.");
      } else return;
      await load();
    } catch (err) { toast(err.message, true); }
  });
  async function load() {
    try { S = await sapi("/api/seller"); }
    catch (e) {
      slot.innerHTML = '<div class="card slot-note">' + esc(e.message) + "</div>";
      return;
    }
    render();
  }
  // Load lazily when the page is first shown, and refresh with panel.
  let loaded = false;
  document.addEventListener("click", (e) => {
    if (e.target.closest('[data-page="seller"]') && !loaded) {
      loaded = true; load();
    }
  });
  document.getElementById("refresh-btn")?.addEventListener("click", () => {
    if (loaded) setTimeout(load, 600);
  });
})();
