// Panelbench viewer module — ABI v1.
//
// Embeddable: rich per-project simulator pages import { loadApp, mount } and
// keep their own chrome; the default shell (index.html) is just the simplest
// possible host of this module.

/**
 * Fetch and instantiate a Panelbench wasm artifact.
 * Uses the ArrayBuffer path (not instantiateStreaming) so wrong MIME types
 * on static hosts never matter.
 */
export async function loadApp(wasmUrl) {
  const res = await fetch(wasmUrl);
  if (!res.ok) throw new Error(`fetching ${wasmUrl}: HTTP ${res.status}`);
  const { instance } = await WebAssembly.instantiate(await res.arrayBuffer(), {});
  const ex = instance.exports;
  for (const name of ["memory", "abi_version", "manifest_ptr", "manifest_len", "surface_ptr", "surface_len", "render", "control"]) {
    if (!(name in ex)) throw new Error(`not a Panelbench artifact: missing export ${name}`);
  }
  const abi = ex.abi_version();
  if (abi !== 1) throw new Error(`app speaks ABI v${abi}; this viewer speaks v1`);
  const manifest = JSON.parse(
    new TextDecoder().decode(new Uint8Array(ex.memory.buffer, ex.manifest_ptr(), ex.manifest_len())),
  );
  return { exports: ex, manifest };
}

/**
 * Mount surfaces + controls into `container` and start the frame loop.
 * opts.scale: (surfaceSpec) => integer CSS scale (default: fit ~512px wide).
 * opts.controlsEl: element to receive control chips (default: appended to container).
 * Returns { manifest, sendControl, destroy }.
 */
export function mount(container, app, opts = {}) {
  const { exports: ex, manifest } = app;
  const doc = container.ownerDocument;
  const scaleFor = opts.scale ?? ((s) => Math.max(1, Math.floor(512 / s.width)));

  const surfaces = manifest.surfaces.map((spec, i) => {
    const wrap = doc.createElement("div");
    wrap.className = `pb-surface pb-look-${spec.look ?? "plain"}`;
    const canvas = doc.createElement("canvas");
    canvas.width = spec.width;
    canvas.height = spec.height;
    canvas.style.imageRendering = "pixelated";
    canvas.style.width = `${spec.width * scaleFor(spec)}px`;
    const name = doc.createElement("div");
    name.className = "pb-surface-name";
    name.textContent = `${spec.name} · ${spec.width}×${spec.height}`;
    wrap.append(canvas, name);
    container.append(wrap);
    return { spec, ctx: canvas.getContext("2d") };
  });

  function sendControl(id, value) {
    ex.control(id, value);
  }

  const controlsEl = opts.controlsEl ?? (() => {
    const el = doc.createElement("div");
    el.className = "pb-controls";
    container.append(el);
    return el;
  })();

  for (const c of manifest.controls ?? []) {
    const group = doc.createElement("div");
    group.className = "pb-control";
    const label = doc.createElement("span");
    label.className = "pb-control-label";
    label.textContent = c.label;
    group.append(label);

    if (c.kind === "button") {
      const b = doc.createElement("button");
      b.className = "pb-chip";
      b.textContent = c.label;
      b.onclick = () => sendControl(c.id, 1);
      label.remove();
      group.append(b);
    } else if (c.kind === "toggle") {
      const b = doc.createElement("button");
      b.className = "pb-chip";
      b.textContent = c.label;
      b.setAttribute("aria-pressed", String(Boolean(c.default)));
      b.onclick = () => {
        const on = b.getAttribute("aria-pressed") !== "true";
        b.setAttribute("aria-pressed", String(on));
        sendControl(c.id, on ? 1 : 0);
      };
      label.remove();
      group.append(b);
    } else if (c.kind === "select") {
      const chips = [];
      c.options.forEach((opt, idx) => {
        const b = doc.createElement("button");
        b.className = "pb-chip";
        b.textContent = opt;
        if (idx === (c.default ?? 0)) b.setAttribute("aria-pressed", "true");
        b.onclick = () => {
          chips.forEach((x) => x.setAttribute("aria-pressed", "false"));
          b.setAttribute("aria-pressed", "true");
          sendControl(c.id, idx);
        };
        chips.push(b);
        group.append(b);
      });
    } else if (c.kind === "slider") {
      const r = doc.createElement("input");
      r.type = "range";
      r.min = c.min ?? 0;
      r.max = c.max ?? 100;
      r.value = c.default ?? r.min;
      r.oninput = () => sendControl(c.id, Number(r.value));
      group.append(r);
    }
    controlsEl.append(group);
  }

  let raf = 0;
  const t0 = performance.now();
  function frame(now) {
    for (let i = 0; i < surfaces.length; i++) {
      ex.render(i, now - t0);
      // Re-derive the view every frame: wasm memory can grow, which
      // reallocates its backing buffer and detaches old views.
      const view = new Uint8ClampedArray(ex.memory.buffer, ex.surface_ptr(i), ex.surface_len(i));
      surfaces[i].ctx.putImageData(new ImageData(view, surfaces[i].spec.width, surfaces[i].spec.height), 0, 0);
    }
    raf = requestAnimationFrame(frame);
  }
  raf = requestAnimationFrame(frame);

  return {
    manifest,
    sendControl,
    destroy() {
      cancelAnimationFrame(raf);
    },
  };
}
