"use strict";
/* Grandgetta C BETA */
document.addEventListener("DOMContentLoaded", function () {
  // QR اشتراک
  var qr = document.getElementById("qr");
  if (qr && typeof ggQrSvg === "function") {
    var svg = ggQrSvg(qr.getAttribute("data-text") || "");
    if (svg) qr.innerHTML = svg;
  }
  // کپی
  document.querySelectorAll("[data-copy]").forEach(function (btn) {
    btn.addEventListener("click", function () {
      var text = btn.getAttribute("data-copy") || "";
      var done = function () {
        var old = btn.textContent;
        btn.textContent = "کپی شد ✓";
        setTimeout(function () { btn.textContent = old; }, 1600);
      };
      if (navigator.clipboard && navigator.clipboard.writeText) {
        navigator.clipboard.writeText(text).then(done).catch(function () { fallback(); });
      } else { fallback(); }
      function fallback() {
        var ta = document.createElement("textarea");
        ta.value = text; ta.style.position = "fixed"; ta.style.opacity = "0";
        document.body.appendChild(ta); ta.select();
        try { document.execCommand("copy"); done(); } catch (e) { /* noop */ }
        document.body.removeChild(ta);
      }
    });
  });
  // تأیید حذف
  document.querySelectorAll("[data-confirm]").forEach(function (btn) {
    btn.addEventListener("click", function (ev) {
      if (!window.confirm(btn.getAttribute("data-confirm"))) ev.preventDefault();
    });
  });
  // جزئیات دقیق هدف
  document.querySelectorAll("[data-detail]").forEach(function (btn) {
    btn.addEventListener("click", function () {
      var el = document.getElementById(btn.getAttribute("data-detail"));
      if (el) el.hidden = !el.hidden;
    });
  });
  // شبیه‌ساز درآمد (عدد فرضی)
  var sim = ["sim-users", "sim-price", "sim-rate"].map(function (id) { return document.getElementById(id); });
  var out = document.getElementById("sim-out");
  if (out && sim[0]) {
    var calc = function () {
      var v = (parseFloat(sim[0].value) || 0) * (parseFloat(sim[1].value) || 0) * (parseFloat(sim[2].value) || 0) / 100;
      out.textContent = Math.round(v).toLocaleString("fa-IR");
    };
    sim.forEach(function (el) { el.addEventListener("input", calc); });
    calc();
  }
});
