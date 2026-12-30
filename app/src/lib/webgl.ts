// A closed 3D view must give its WebGL context back at once: `dispose()`
// alone leaves the context alive until garbage collection, and WebKit and
// WebView2 keep only about 16 of them, so switching views and jobs ran into
// "Too many active WebGL contexts" and lost the live view's context (ERRU-008).

/** What `releaseRenderer` needs of a three.js WebGLRenderer. */
export interface Releasable {
  dispose(): void;
  forceContextLoss(): void;
  domElement: { remove(): void };
}

/** Frees the renderer's GPU resources, loses its context now and removes its canvas. */
export function releaseRenderer(r: Releasable): void {
  r.dispose();
  r.forceContextLoss();
  r.domElement.remove();
}

/** What `disposeTree` needs of a three.js object, and of the renderer that drew it. */
interface Disposable {
  dispose(): void;
}
export interface Tree {
  traverse(visit: (o: object) => void): void;
}
export interface Drawer {
  /** What the renderer keeps per material: its uniforms, with textures of its own among them. */
  properties: { get(o: object): unknown };
  info: { memory: { geometries: number; textures: number } };
}

/** The textures among the values of `o` (a material's own ones). */
const texturesIn = (values: unknown[]) => values.filter((v): v is Disposable => !!(v as { isTexture?: boolean } | null)?.isTexture);

/**
 * Frees the geometries, materials and textures of every object under
 * `root`, and the `others` (materials not in use now). The textures three.js
 * adds to a material by itself (the reflection table of a standard material)
 * are shared by every view of the page and would hold on to this renderer;
 * another view that still draws loads its own again.
 */
export function disposeTree(root: Tree, renderer: Drawer, others: Iterable<Disposable> = []): void {
  const all = new Set<Disposable>(others);
  root.traverse((o) => {
    const { geometry, material } = o as { geometry?: Disposable; material?: Disposable | Disposable[] };
    if (geometry) geometry.dispose();
    for (const m of [material ?? []].flat()) all.add(m);
  });
  const textures = new Set<Disposable>();
  for (const m of all) {
    const uniforms = (renderer.properties.get(m) as { uniforms?: Record<string, { value: unknown }> } | undefined)?.uniforms;
    for (const x of texturesIn([...Object.values(m), ...Object.values(uniforms ?? {}).map((u) => u.value)])) textures.add(x);
  }
  for (const x of textures) x.dispose();
  for (const m of all) m.dispose();
}

/**
 * Tells when the canvas's WebGL context is lost (graphics driver restart,
 * sleep, too many contexts) and when it is back (PROD-010). A lost context
 * comes back only where the loss was answered with `preventDefault`. Returns
 * what removes the listeners.
 */
export function watchContext(canvas: EventTarget, on: { lost: () => void; restored: () => void }): () => void {
  const lost = (e: Event) => {
    e.preventDefault();
    on.lost();
  };
  const restored = () => on.restored();
  canvas.addEventListener("webglcontextlost", lost);
  canvas.addEventListener("webglcontextrestored", restored);
  return () => {
    canvas.removeEventListener("webglcontextlost", lost);
    canvas.removeEventListener("webglcontextrestored", restored);
  };
}
