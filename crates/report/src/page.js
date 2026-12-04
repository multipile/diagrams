// Shows one case at a time, by the address's #<group>/<name>; switches a
// case's stage tabs; and traces an id: every line of every stage naming it.
(function () {
  var sections = Array.prototype.slice.call(document.querySelectorAll("section.case"));
  var links = Array.prototype.slice.call(document.querySelectorAll(".side a[data-case]"));
  var pick = document.getElementById("pick");

  function show(key) {
    var chosen = sections.filter(function (s) { return s.id === key; })[0] || sections[0];
    sections.forEach(function (s) { s.hidden = s !== chosen; });
    links.forEach(function (a) { a.setAttribute("aria-current", chosen && a.dataset.case === chosen.id ? "true" : "false"); });
    if (pick && chosen) pick.value = chosen.id;
    var empty = document.querySelector(".empty");
    if (empty) empty.hidden = !!chosen;
  }

  function route() {
    var key = "";
    try { key = decodeURIComponent(location.hash.slice(1)); } catch (e) { key = location.hash.slice(1); }
    show(key);
  }

  function tab(section, name) {
    section.querySelectorAll(".tabs button").forEach(function (b) {
      b.setAttribute("aria-selected", b.dataset.tab === name ? "true" : "false");
    });
    section.querySelectorAll("pre.stage").forEach(function (p) { p.hidden = p.dataset.stage !== name; });
  }

  function trace(section, id) {
    section.querySelectorAll(".id.on").forEach(function (e) { e.classList.remove("on"); });
    section.querySelectorAll(".ln.hit").forEach(function (e) { e.classList.remove("hit"); });
    var panel = section.querySelector(".trace");
    if (!panel) return;
    panel.hidden = false;
    panel.querySelector(".traced").textContent = id;
    var found = panel.querySelector(".found");
    found.textContent = "";
    var any = false;
    section.querySelectorAll("pre.stage").forEach(function (pre) {
      var lines = [];
      pre.querySelectorAll(".id").forEach(function (e) {
        if (e.dataset.id !== id) return;
        e.classList.add("on");
        var line = e.closest(".ln");
        if (line && lines.indexOf(line) < 0) { line.classList.add("hit"); lines.push(line); }
      });
      if (!lines.length) return;
      any = true;
      var h = document.createElement("h4");
      var b = document.createElement("button");
      b.type = "button";
      b.textContent = pre.dataset.stage;
      b.addEventListener("click", function () { tab(section, pre.dataset.stage); });
      h.appendChild(b);
      found.appendChild(h);
      var out = document.createElement("pre");
      lines.forEach(function (line) {
        var l = document.createElement("span");
        l.className = "ln";
        l.textContent = line.textContent;
        out.appendChild(l);
      });
      found.appendChild(out);
    });
    if (!any) {
      var p = document.createElement("p");
      p.className = "none";
      p.textContent = "No stage names it.";
      found.appendChild(p);
    }
  }

  document.addEventListener("click", function (event) {
    var target = event.target;
    var section = target.closest && target.closest("section.case");
    if (!section) return;
    if (target.matches(".tabs button")) { tab(section, target.dataset.tab); return; }
    if (target.matches(".id")) { trace(section, target.dataset.id); }
  });

  if (pick) pick.addEventListener("change", function () { location.hash = pick.value; });
  window.addEventListener("hashchange", function () { route(); window.scrollTo(0, 0); });
  route();
})();
