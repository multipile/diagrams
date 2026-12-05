// The page works without this script: the style shows the case the address
// names. The script marks that case in the list, switches a case's stage
// tabs (by click or arrow keys), and traces an id: every line of every
// stage naming it. When the page holds Mermaid, it draws the Mermaid of the
// case shown, once: Mermaid measures what it draws, and a hidden case
// measures nothing.
(function () {
  var sections = Array.prototype.slice.call(document.querySelectorAll("section.case"));
  var links = Array.prototype.slice.call(document.querySelectorAll(".side a[data-case]"));
  var pick = document.getElementById("pick");
  var mermaid = window.mermaid;
  var drawn = 0;
  if (mermaid) {
    // On paper in either theme, as the pictures are.
    mermaid.initialize({ startOnLoad: false, securityLevel: "strict", theme: "default" });
  }

  function draw(section) {
    if (!mermaid || !section) return;
    section.querySelectorAll(".card.mermaid:not([data-drawn])").forEach(function (card) {
      card.dataset.drawn = "true";
      var into = card.querySelector(".mermaid-drawn");
      var text = card.querySelector(".mermaid-text");
      if (!into || !text) return;
      drawn += 1;
      mermaid.render("mermaid-" + drawn, text.textContent).then(function (result) {
        into.innerHTML = result.svg;
      }, function (error) {
        var pre = document.createElement("pre");
        pre.className = "error";
        pre.textContent = "Mermaid could not draw it: " + (error && error.message ? error.message : error);
        into.replaceWith(pre);
        card.querySelector("details").open = true;
      });
    });
  }

  function route() {
    var key = "";
    try { key = decodeURIComponent(location.hash.slice(1)); } catch (e) { key = location.hash.slice(1); }
    var chosen = sections.filter(function (s) { return s.id === key; })[0] || sections[0];
    links.forEach(function (a) {
      if (chosen && a.dataset.case === chosen.id) a.setAttribute("aria-current", "true");
      else a.removeAttribute("aria-current");
    });
    if (pick && chosen) pick.value = chosen.id;
    draw(chosen);
  }

  function tab(section, name, focus) {
    section.querySelectorAll(".tabs [role=tab]").forEach(function (b) {
      var on = b.dataset.tab === name;
      b.setAttribute("aria-selected", on ? "true" : "false");
      b.tabIndex = on ? 0 : -1;
      if (on && focus) b.focus();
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
      b.addEventListener("click", function () { tab(section, pre.dataset.stage, true); });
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
    var target = event.target.closest && event.target.closest("[role=tab], .id");
    var section = target && target.closest("section.case");
    if (!section) return;
    if (target.matches("[role=tab]")) tab(section, target.dataset.tab, false);
    else trace(section, target.dataset.id);
  });

  document.addEventListener("keydown", function (event) {
    var current = event.target;
    if (!current.matches || !current.matches("[role=tab]")) return;
    var tabs = Array.prototype.slice.call(current.parentNode.querySelectorAll("[role=tab]"));
    var at = tabs.indexOf(current);
    var next = { ArrowRight: at + 1, ArrowLeft: at - 1, Home: 0, End: tabs.length - 1 }[event.key];
    if (next === undefined) return;
    event.preventDefault();
    var to = tabs[(next + tabs.length) % tabs.length];
    tab(current.closest("section.case"), to.dataset.tab, true);
  });

  if (pick) pick.addEventListener("change", function () { location.hash = pick.value; });
  window.addEventListener("hashchange", function () { route(); window.scrollTo(0, 0); });
  route();
})();
