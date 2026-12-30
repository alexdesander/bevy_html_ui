// The recording script. The recorder appends it to a case after `</html>`, so
// the parser puts it last in the body, and the text nodes of the case stay as
// they were. Before this code, the recorder defines
//
//   REQUEST = {
//     props: [names],         // `::before color` names a pseudo-element's
//     selectors: [selectors],
//     points: [[x, y]],
//     steps: bool,            // the recorder drives the page
//     ime: bool,              // the steps have compositions
//   }
//
// Without `steps`, the script leaves its result in the document. With `steps`,
// the document stays as it is: the result goes to `window.htmlUiResult`, and
// `window.htmlUiStep(point)` gives what happened since its last call. That is
// the events, the elements at `point` and at each of `REQUEST.points`, each
// element's computed value of each of `REQUEST.props`, and in a case with an
// `input`, `textarea`, `select` or `progress` the states and values of controls.
(() => {
  // The script leaves the tree, so that `:last-child` and the like see only the
  // case.
  document.currentScript.remove();
  // Every font of the case starts to load here, which holds back the load
  // event until it has loaded.
  document.fonts.forEach((face) => face.load().catch(() => {}));

  const rect = (r) => [r.x, r.y, r.width, r.height];
  const kept = (node) =>
    node.nodeType === Node.ELEMENT_NODE || node.nodeType === Node.TEXT_NODE;
  const paths = new Map();
  const value = (node, name) => {
    const [, pseudo, property] = /^(?:(::\S+) )?(.*)$/.exec(name);
    return getComputedStyle(node, pseudo).getPropertyValue(property);
  };

  const record = (node, path) => {
    paths.set(node, path);
    if (node.nodeType === Node.TEXT_NODE) {
      const range = document.createRange();
      range.selectNodeContents(node);
      return { text: node.data, rects: [...range.getClientRects()].map(rect) };
    }
    return {
      tag: node.localName,
      attributes: [...node.attributes].map((a) => [a.name, a.value]),
      rect: node.getClientRects().length > 0 ? rect(node.getBoundingClientRect()) : null,
      props: REQUEST.props.map((name) => [name, value(node, name)]),
      children: children(node, path),
    };
  };
  const children = (node, path) =>
    [...node.childNodes].filter(kept).map((child, index) => record(child, [...path, index]));

  // What happened during the steps, as [type, target, motion, details]. `motion`
  // is [name, elapsedTime, pseudoElement] for a transition or animation event.
  // `details` is { data, isComposing } for a composition event, and for an input
  // event of a case with compositions. Both are null for any other event.
  const log = [];
  if (REQUEST.steps) {
    const types = [
      "pointerdown", "pointerup", "pointermove", "pointerover", "pointerout",
      "pointerenter", "pointerleave", "click", "dblclick", "wheel", "keydown",
      "keyup", "focus", "blur", "focusin", "focusout", "scroll", "input", "change",
      "compositionstart", "compositionupdate", "compositionend",
      "transitionrun", "transitionstart", "transitionend", "transitioncancel",
      "animationstart", "animationiteration", "animationend", "animationcancel",
    ];
    const motion = (event) =>
      event instanceof TransitionEvent
        ? [event.propertyName, event.elapsedTime, event.pseudoElement]
        : event instanceof AnimationEvent
          ? [event.animationName, event.elapsedTime, event.pseudoElement]
          : null;
    const details = (event) =>
      event instanceof CompositionEvent || (REQUEST.ime && event instanceof InputEvent)
        ? { data: event.data, isComposing: event.isComposing }
        : null;
    // The window captures every event before the elements of the case see it.
    for (const type of types) {
      addEventListener(type, (event) => log.push([type, event.target, motion(event), details(event)]), {
        capture: true,
        passive: true,
      });
    }
    // Chromium sends enter and leave events only to an element that listens for
    // them. The parser is past every element of the case here.
    for (const element of document.querySelectorAll("*")) {
      for (const type of ["pointerenter", "pointerleave"]) {
        element.addEventListener(type, () => {}, { passive: true });
      }
    }
  }

  const write = (result) => {
    if (REQUEST.steps) {
      window.htmlUiResult = JSON.stringify(result);
      return;
    }
    const out = document.createElement("script");
    out.type = "application/json";
    out.id = "html-ui-fixture";
    out.textContent = JSON.stringify(result).replaceAll("<", "\\u003c");
    document.documentElement.append(out);
  };
  const measure = () => {
    // A case must not be measured with a fallback font.
    const missing = [...document.fonts]
      .filter((face) => face.status !== "loaded")
      .map((face) => `${face.family} (${face.status})`);
    if (missing.length > 0) {
      write({ error: `a font of the case did not load: ${missing.join(", ")}` });
      return;
    }
    // All of this is measured before the document changes.
    write({
      viewport: [window.innerWidth, window.innerHeight],
      tree: children(document, []),
      selectors: REQUEST.selectors.map((selector) => {
        try {
          return [...document.querySelectorAll(selector)].map((element) => paths.get(element));
        } catch {
          return null;
        }
      }),
      // Topmost first, as hit testing finds them in paint order.
      points: REQUEST.points.map(([x, y]) =>
        document.elementsFromPoint(x, y).map((element) => paths.get(element)),
      ),
    });
  };
  const target = (target) =>
    target === window ? "window" : target === document ? "document" : (paths.get(target) ?? null);
  const matching = (selector) =>
    [...document.querySelectorAll(selector)].map((element) => paths.get(element) ?? null);
  // Decided before the first step, so that all steps of a case have the same
  // lines.
  const controls =
    REQUEST.steps && document.querySelector("input, textarea, select, progress") !== null;
  // Like `matching`, but null for a pseudo-class that Chromium does not know.
  const known = (selector) => {
    try {
      return matching(selector);
    } catch {
      return null;
    }
  };
  const controlStates = () => ({
    states: [
      ":checked", ":disabled", ":enabled", ":placeholder-shown", ":indeterminate",
      ":read-write", ":open",
    ].map((name) => [name, known(name)]),
    controls: [...document.querySelectorAll("input, textarea, select, progress")].map((element) => {
      const state = { path: paths.get(element) ?? null, value: String(element.value) };
      if (element.localName === "input" || element.localName === "textarea") {
        if (element.type === "checkbox" || element.type === "radio") {
          state.checked = element.checked;
        }
        if (element.type === "checkbox") {
          state.indeterminate = element.indeterminate;
        }
        // Only the kinds with a text selection, as the DOM defines them.
        if (element.selectionStart !== null) {
          if (document.activeElement === element) {
            state.selection = [
              element.selectionStart, element.selectionEnd, element.selectionDirection,
            ];
          }
          state.scrollLeft = element.scrollLeft;
        }
      } else if (element.localName === "select") {
        state.selectedIndex = element.selectedIndex;
      }
      return state;
    }),
  });
  window.htmlUiStep = (point) => {
    const scrolled = [...document.querySelectorAll("*")]
      .filter((e) => e !== document.scrollingElement && (e.scrollLeft !== 0 || e.scrollTop !== 0))
      .map((e) => [paths.get(e) ?? null, e.scrollLeft, e.scrollTop]);
    if (window.scrollX !== 0 || window.scrollY !== 0) {
      scrolled.unshift(["viewport", window.scrollX, window.scrollY]);
    }
    const active = document.activeElement;
    return JSON.stringify({
      events: log.splice(0).map(([type, at, motion, details]) => [type, target(at), motion, details]),
      hover: matching(":hover"),
      active: matching(":active"),
      focus: matching(":focus"),
      focusVisible: matching(":focus-visible"),
      focusWithin: matching(":focus-within"),
      activeElement: active === null ? null : (paths.get(active) ?? null),
      offsets: scrolled,
      at:
        point === null
          ? null
          : document.elementsFromPoint(...point).map((element) => paths.get(element) ?? null),
      points: REQUEST.points.map(([x, y]) =>
        document.elementsFromPoint(x, y).map((element) => paths.get(element) ?? null),
      ),
      props: [...document.querySelectorAll("*")].flatMap((element) =>
        REQUEST.props.map((name) => [paths.get(element) ?? null, name, value(element, name)]),
      ),
      ...(controls ? controlStates() : {}),
    });
  };
  // Chromium dumps the document only after the load event is over. `measure`
  // runs in it and does not wait, so the result is always in the dump.
  window.addEventListener("load", measure);
})();
