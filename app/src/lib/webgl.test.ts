import * as THREE from "three";
import { describe, expect, it } from "vitest";
import { disposeTree, releaseRenderer, watchContext } from "./webgl";

describe("releaseRenderer (ERRU-008)", () => {
  it("disposes, loses the WebGL context and removes the canvas", () => {
    const calls: string[] = [];
    releaseRenderer({
      dispose: () => calls.push("dispose"),
      forceContextLoss: () => calls.push("lose"),
      domElement: { remove: () => calls.push("remove") },
    });
    expect(calls).toEqual(["dispose", "lose", "remove"]);
  });
});

describe("disposeTree (GAP-UI-002)", () => {
  /** The names of what is disposed, in no order that matters. */
  function watched() {
    const gone: string[] = [];
    const watch = <T extends { addEventListener(type: "dispose", f: () => void): void }>(name: string, o: T) => {
      o.addEventListener("dispose", () => gone.push(name));
      return o;
    };
    return { gone, watch };
  }

  it("frees every geometry, material and texture under the root, a shared one once", () => {
    const { gone, watch } = watched();
    const root = new THREE.Group();
    const inner = new THREE.Group();
    root.add(inner, new THREE.HemisphereLight());
    const map = watch("map", new THREE.Texture());
    const shared = watch("shared", new THREE.MeshStandardMaterial({ map }));
    root.add(new THREE.Mesh(watch("g1", new THREE.BufferGeometry()), shared));
    inner.add(new THREE.Mesh(watch("g2", new THREE.BufferGeometry()), [shared, watch("second", new THREE.MeshStandardMaterial())]));
    // What three.js puts into a material's uniforms by itself, and a
    // material not in use now (the one of a selected wall).
    const table = watch("table", new THREE.DataTexture());
    const uniforms = { dfgLUT: { value: table }, opacity: { value: 1 }, none: { value: null } };
    const renderer = { properties: { get: (o: object) => (o === shared ? { uniforms } : {}) }, info: { memory: { geometries: 0, textures: 0 } } };
    disposeTree(root, renderer, [shared, watch("spare", new THREE.MeshStandardMaterial())]);
    expect(gone.sort()).toEqual(["g1", "g2", "map", "second", "shared", "spare", "table"]);
  });
});

describe("watchContext (GAP-UI-002)", () => {
  it("answers a lost context, so it can come back, and tells of both until it is removed", () => {
    const canvas = new EventTarget();
    const told: string[] = [];
    const stop = watchContext(canvas, { lost: () => told.push("lost"), restored: () => told.push("restored") });
    const lose = () => new Event("webglcontextlost", { cancelable: true });
    const first = lose();
    canvas.dispatchEvent(first);
    expect(first.defaultPrevented).toBe(true);
    canvas.dispatchEvent(new Event("webglcontextrestored"));
    expect(told).toEqual(["lost", "restored"]);
    stop();
    canvas.dispatchEvent(lose());
    canvas.dispatchEvent(new Event("webglcontextrestored"));
    expect(told).toEqual(["lost", "restored"]);
  });
});
