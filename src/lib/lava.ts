import type { Painter } from "./drift";
import { blobsAt, type Blob } from "./glow";

type Rgb = readonly [number, number, number];

export interface LavaLook {
  colors: readonly [Rgb, Rgb];
  /** The most any point is covered, 0 to 1. */
  share: number;
}

/** Across the canvas; the browser stretches it to the window, which also softens it. */
const WIDTH = 240;
/** Radius of a drop, against the square root of the canvas's area. */
const RADIUS = 0.165;
/** The sum of what the drops add at which there is lava. */
const EDGE = 0.62;

/** Fills `out` (RGBA) with the drops: near each other they add up past the edge, so they join. */
export function pour(out: Uint8ClampedArray, width: number, height: number, blobs: Blob[], { colors, share }: LavaLook) {
  const [one, two] = colors;
  const unit = Math.sqrt(width * height);
  const reach = blobs.map((b) => (unit * RADIUS * b.size * b.swell) ** 2);
  let at = 0;
  for (let y = 0; y < height; y++)
    for (let x = 0; x < width; x++) {
      let all = 0;
      let second = 0;
      for (let i = 0; i < blobs.length; i++) {
        const blob = blobs[i];
        const pull = reach[i] / ((x - blob.x) ** 2 + (y - blob.y) ** 2 + reach[i] * 0.35);
        all += pull;
        if (blob.second) second += pull;
      }
      const over = Math.min(1, Math.max(0, (all - EDGE) / EDGE));
      const body = over * over * (3 - 2 * over) * 0.95;
      const halo = Math.min(1, all / 0.9) ** 2 * 0.28;
      const mixed = second / all;
      out[at] = one[0] + (two[0] - one[0]) * mixed;
      out[at + 1] = one[1] + (two[1] - one[1]) * mixed;
      out[at + 2] = one[2] + (two[2] - one[2]) * mixed;
      out[at + 3] = 255 * share * Math.max(body, halo);
      at += 4;
    }
}

/** As many as the shader has room for. */
const MOST = 8;

const VERTEX = `#version 300 es
void main() {
  gl_Position = vec4(vec2(gl_VertexID == 1 ? 3 : -1, gl_VertexID == 2 ? 3 : -1), 0, 1);
}`;

/** The same as `pour`, on the graphics card. */
const DROPS = `#version 300 es
precision highp float;
out vec4 color;
uniform float height, share;
uniform int count;
/** Each drop: where it is, its reach, and 1 in the second colour. */
uniform vec4 drops[${MOST}];
uniform vec3 one, two;
void main() {
  vec2 at = vec2(gl_FragCoord.x, height - gl_FragCoord.y) - 0.5;
  float all = 0.0, second = 0.0;
  for (int i = 0; i < count; i++) {
    vec2 off = at - drops[i].xy;
    float pull = drops[i].z / (dot(off, off) + drops[i].z * 0.35);
    all += pull;
    second += pull * drops[i].w;
  }
  float over = clamp((all - ${EDGE}) / ${EDGE}, 0.0, 1.0);
  float body = over * over * (3.0 - 2.0 * over) * 0.95;
  float near = min(1.0, all / 0.9);
  float covered = share * max(body, near * near * 0.28);
  color = vec4(mix(one, two, second / all) * covered, covered);
}`;

/** Draws the drops at the canvas's size. */
type Pour = (blobs: Blob[], look: LavaLook) => void;

function onCard(canvas: HTMLCanvasElement): Pour | null {
  // Where the "card" is the processor after all, `pour` costs less.
  const gl = canvas.getContext("webgl2", { antialias: false, depth: false, failIfMajorPerformanceCaveat: true });
  if (!gl) return null;
  const program = gl.createProgram();
  for (const [type, source] of [
    [gl.VERTEX_SHADER, VERTEX],
    [gl.FRAGMENT_SHADER, DROPS],
  ] as const) {
    const shader = gl.createShader(type)!;
    gl.shaderSource(shader, source);
    gl.compileShader(shader);
    gl.attachShader(program, shader);
  }
  gl.linkProgram(program);
  if (!gl.getProgramParameter(program, gl.LINK_STATUS)) return null;
  gl.useProgram(program);
  const place = (name: string) => gl.getUniformLocation(program, name);
  const at = { height: place("height"), share: place("share"), count: place("count"), drops: place("drops"), one: place("one"), two: place("two") };
  const drops = new Float32Array(MOST * 4);
  return (blobs, { colors, share }) => {
    const { width, height } = canvas;
    const unit = Math.sqrt(width * height);
    blobs.forEach((b, i) => drops.set([b.x, b.y, (unit * RADIUS * b.size * b.swell) ** 2, b.second ? 1 : 0], i * 4));
    gl.viewport(0, 0, width, height);
    gl.uniform1f(at.height, height);
    gl.uniform1f(at.share, share);
    gl.uniform1i(at.count, blobs.length);
    gl.uniform4fv(at.drops, drops);
    gl.uniform3f(at.one, colors[0][0] / 255, colors[0][1] / 255, colors[0][2] / 255);
    gl.uniform3f(at.two, colors[1][0] / 255, colors[1][1] / 255, colors[1][2] / 255);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
  };
}

function onProcessor(canvas: HTMLCanvasElement): Pour | null {
  const context = canvas.getContext("2d");
  let image: ImageData | null = null;
  return (
    context &&
    ((blobs, look) => {
      const { width, height } = canvas;
      if (image?.width !== width || image.height !== height) image = context.createImageData(width, height);
      pour(image.data, width, height, blobs, look);
      context.putImageData(image, 0, 0);
    })
  );
}

/** Drops with an edge that melt together and part again, on a small canvas drawn anew for every step (ADR-0029). */
export function lava(box: HTMLElement, look: () => LavaLook): Painter {
  let canvas: HTMLCanvasElement;
  let draw: Pour | null;
  let last = 0;
  /** A canvas keeps the first kind of drawing it was asked for, so another kind needs another canvas. */
  const start = (kinds: ((canvas: HTMLCanvasElement) => Pour | null)[]) => {
    for (const kind of kinds) {
      canvas = document.createElement("canvas");
      canvas.className = "size-full";
      draw = kind(canvas);
      if (draw) break;
    }
    // The driver was updated or gave up: go on without the card.
    canvas.addEventListener("webglcontextlost", () => {
      if (!canvas.isConnected) return;
      start([onProcessor]);
      show(last);
    });
    box.replaceChildren(canvas);
  };
  let height = 0;
  const fit = () => {
    height = box.clientWidth && Math.max(40, Math.round((WIDTH * box.clientHeight) / box.clientWidth));
  };
  const show = (u: number) => {
    last = u;
    if (!draw || !height) return;
    if (canvas.height !== height || canvas.width !== WIDTH) {
      canvas.width = WIDTH;
      canvas.height = height;
    }
    draw(blobsAt(u, WIDTH, height), look());
  };
  start([onCard, onProcessor]);
  return { fit, show, remove: () => canvas.remove() };
}
