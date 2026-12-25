(() => {
  const send = (message) => parent.postMessage({ alternet: 1, ...message }, "*");
  const report = () =>
    send({ kind: "nav", path: location.pathname + location.hash, title: document.title });
  addEventListener("DOMContentLoaded", report);
  addEventListener("hashchange", report);
  addEventListener("popstate", report);
  addEventListener("click", (event) => {
    const link = event.target instanceof Element && event.target.closest("a[href]");
    if (!link || event.defaultPrevented) return;
    const url = new URL(link.href, document.baseURI);
    const sameSite = url.protocol === location.protocol && url.host === location.host;
    if (sameSite) {
      // New windows are not available inside the frame.
      if (link.target && link.target !== "_self") {
        event.preventDefault();
        location.href = url.href;
      }
      return;
    }
    if (url.protocol === "alter:") {
      event.preventDefault();
      send({ kind: "open", url: url.href });
    } else if (["http:", "https:", "mailto:", "alterchat:"].includes(url.protocol)) {
      event.preventDefault();
      send({ kind: "external", url: url.href });
    }
  });
})();
