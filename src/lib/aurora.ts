/**
 * The aurora of the Visualizer: curtains of light over mountains and a lake, drawn by WebGL.
 *
 * Two passes. The curtains cost the most and are soft, so they are drawn small; the stars, the
 * mountains and the water, which are sharp, are drawn over them at the size of the window.
 */
import type { Levels } from "./visualizer";

const VERTEX = `#version 300 es
void main() {
  gl_Position = vec4(vec2(gl_VertexID == 1 ? 3 : -1, gl_VertexID == 2 ? 3 : -1), 0, 1);
}`;

const SHARED = `#version 300 es
precision highp float;
out vec4 color;
uniform vec2 size;
uniform float time;
/** Where the water meets the mountains, from the bottom. */
const float HORIZON = 0.27;
`;

const CURTAINS = `${SHARED}
uniform sampler2D noise;
uniform vec3 low, high;
uniform float bass, middle, treble;
uniform float bands[48];

/** Smooth noise from 0 to 1, one cell a unit. */
float at(vec2 p) {
  vec2 cell = floor(p), f = fract(p);
  f = f * f * (3.0 - 2.0 * f);
  return texture(noise, (cell + f + 0.5) / 256.0).r;
}

/** How much light stands over a point of the ground: thin winding sheets, with rays along them. */
float sheets(vec2 p) {
  float flow = time * 0.05;
  p += 0.9 * vec2(at(p * 0.55 + flow), at(p * 0.55 + 31.0 - flow * 0.8)) * (0.7 + 0.6 * middle);
  float a = at(p * vec2(0.42, 0.75) + vec2(flow, 9.0)) - 0.5;
  float b = at(p * vec2(0.36, 0.95) + vec2(57.0 - flow * 0.7, 3.0)) - 0.5;
  float sheet = exp(-a * a * 420.0) + 0.6 * exp(-b * b * 620.0);
  float rays = 0.35 + 1.1 * at(p * 7.0 + vec2(time * 0.35, 0)) * at(p * 17.0 - vec2(time * 0.6, 0)) * (1.2 + 1.8 * treble);
  // They come and go across the sky.
  return sheet * rays * smoothstep(0.22, 0.68, at(p * 0.23 + vec2(flow * 0.6, 80.0)));
}

void main() {
  vec2 uv = gl_FragCoord.xy / size;
  float up = uv.y;
  vec3 ray = normalize(vec3((uv.x - 0.5) * min(size.x / size.y, 2.4), up * 0.95 + 0.05, 1.05));
  // The bass stands in the middle of the sky, the treble at both ends.
  float place = abs(uv.x - 0.5) * 2.0 * 46.0;
  int band = int(place);
  float heard = mix(bands[band], bands[band + 1], fract(place));
  float jitter = fract(sin(dot(gl_FragCoord.xy, vec2(12.9898, 78.233))) * 43758.5453);
  vec3 light = vec3(0);
  const int STEPS = 40;
  float tall = 1.5 + 1.1 * heard + 0.5 * bass;
  for (int i = 0; i < STEPS; i++) {
    float h = (float(i) + jitter) / float(STEPS);
    // Each step is a level of the air; a sheet is the same at all of them, so it stands upright.
    float level = 1.0 + h * tall;
    vec2 ground = ray.xz / ray.y * level;
    float far = exp(-0.16 * length(ground));
    float glow = smoothstep(0.0, 0.05, h) * exp(-h * 2.9);
    light += mix(low, high, smoothstep(0.06, 0.5, h)) * (1.0 + 0.9 * h) * sheets(ground * 0.85) * glow * far;
  }
  light *= 9.0 / float(STEPS) * (0.75 + 0.9 * bass + 1.1 * heard);
  // Dark where the buttons are, and thin air at the horizon.
  light *= smoothstep(1.02, 0.72, up) * smoothstep(-0.02, 0.12, up);
  color = vec4(1.0 - exp(-light * 1.6), 1);
}`;

const SCENE = `${SHARED}
uniform sampler2D curtains;
uniform vec3 night, low;
uniform float treble, bass;

float hash(vec2 p) {
  p = fract(p * vec2(123.34, 456.21));
  p += dot(p, p + 45.32);
  return fract(p.x * p.y);
}
float hill(float x) {
  float i = floor(x), f = fract(x);
  return mix(hash(vec2(i, 7)), hash(vec2(i + 1.0, 7)), f * f * (3.0 - 2.0 * f));
}
float range(float x, float seed) {
  x += seed;
  return hill(x) * 0.55 + hill(x * 2.3) * 0.27 + hill(x * 5.1) * 0.12 + hill(x * 13.0) * 0.045 + hill(x * 31.0) * 0.015;
}

vec3 stars(vec2 px) {
  vec3 sum = vec3(0);
  for (int i = 0; i < 2; i++) {
    float cell = i == 0 ? 26.0 : 61.0;
    vec2 id = floor(px / cell);
    float pick = hash(id + float(i) * 17.0);
    if (pick < 0.55) continue;
    vec2 off = (vec2(hash(id + 3.1), hash(id + 8.7)) * 0.7 + 0.15) * cell;
    float d = length(px - id * cell - off);
    float bright = pow((pick - 0.55) / 0.45, 3.5) * 1.3;
    float twinkle = 0.75 + 0.25 * sin(time * (1.0 + 3.0 * hash(id + 5.0)) + pick * 90.0);
    sum += mix(vec3(0.75, 0.85, 1), vec3(1, 0.93, 0.82), hash(id + 1.0)) * bright * twinkle * smoothstep(1.5 + float(i) * 0.7, 0.1, d);
  }
  return sum;
}

/** The curtains, with the grain of their steps smoothed away. */
vec3 glowing(vec2 uv) {
  vec2 one = 1.1 / vec2(textureSize(curtains, 0));
  vec3 sum = texture(curtains, uv).rgb * 2.0;
  sum += texture(curtains, uv + one).rgb + texture(curtains, uv - one).rgb;
  sum += texture(curtains, uv + vec2(one.x, -one.y)).rgb + texture(curtains, uv + vec2(-one.x, one.y)).rgb;
  // Along the rays, where there is nothing sharp to lose.
  sum += texture(curtains, uv + vec2(0, one.y * 2.5)).rgb + texture(curtains, uv - vec2(0, one.y * 2.5)).rgb;
  return sum / 8.0;
}

/** The sky and the mountains, \`y\` from the horizon up. */
vec3 view(vec2 uv, float y, bool mirrored) {
  float up = y / (1.0 - HORIZON);
  vec3 aurora = glowing(vec2(uv.x, clamp(up, 0.002, 0.998)));
  vec3 sky = night * (0.75 + 0.5 * exp(-up * 3.0)) + low * 0.05 * exp(-up * 6.0) * (0.6 + bass);
  vec3 shown = sky + aurora;
  if (!mirrored) shown += stars(gl_FragCoord.xy * 1080.0 / size.y) * (1.0 - clamp(dot(aurora, vec3(0.7)), 0.0, 0.9)) * smoothstep(0.0, 0.25, up);
  float wide = uv.x * size.x / size.y, soft = 1.5 / size.y;
  // The light on the mountains comes from the whole sky over them.
  vec3 near = vec3(0);
  for (int i = -3; i <= 3; i++) near += texture(curtains, vec2(uv.x + float(i) * 0.045 + 0.004 * sin(uv.x * 40.0), 0.3 + 0.05 * float(i & 1))).rgb / 7.0;
  float back = 0.035 + 0.13 * range(wide * 2.1, 4.0);
  shown = mix(shown, night * 0.8 + near * 0.16 + low * 0.03, smoothstep(back + soft, back - soft, y));
  float front = 0.004 + 0.085 * range(wide * 3.4, 40.0) * smoothstep(-0.1, 0.9, abs(uv.x - 0.45) * 2.0 + 0.25);
  return mix(shown, night * 0.35 + near * 0.025, smoothstep(front + soft, front - soft, y));
}

void main() {
  vec2 uv = gl_FragCoord.xy / size;
  float y = uv.y - HORIZON;
  vec3 shown;
  if (y >= 0.0) {
    shown = view(uv, y, false);
  } else {
    // Still water: the ripples lie flatter and closer together towards the far shore.
    float depth = -y / HORIZON, line = 1.0 / (depth + 0.06);
    float ripple = sin(line * 26.0 + time * 1.1 + sin(uv.x * 9.0 + time * 0.3) * 1.6) + 0.6 * sin(line * 61.0 - time * 1.7 + uv.x * 23.0);
    vec2 bent = uv + vec2(ripple * 0.0035 * (0.3 + depth), 0);
    vec3 a = view(bent, -y * 1.7 + ripple * 0.006 * depth, true), b = view(bent, -y * 1.7 + 0.03 * depth + 0.004, true);
    shown = (a + b) * 0.5 * mix(0.85, 0.2, smoothstep(0.0, 0.95, depth)) + night * 0.35;
    shown += low * 0.05 * exp(-depth * 40.0);
  }
  shown *= 1.0 - 0.28 * dot(uv - 0.5, uv - 0.5) * 2.0;
  // Grain hides the steps between dark shades.
  color = vec4(shown + (hash(gl_FragCoord.xy + fract(time)) - 0.5) / 160.0, 1);
}`;

export type Light = [r: number, g: number, b: number];

const toLight = (hex: string) => [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255) as Light;

/** The colour at the foot of the curtains, from the Accent, and the one they fade into higher up. */
export function auroraColors(accent: string, glow: string): { low: Light; high: Light } {
  const [r, g, b] = toLight(accent);
  const most = Math.max(r, g, b, 0.01);
  const grey = (Math.min(r, g, b) / most) * 0.75;
  // Without the white in it, or a pale Accent would light the sky like fog.
  const low = [r, g, b].map((c) => Math.max(0, (c / most - grey) / (1 - grey))) as Light;
  const other = toLight(glow);
  const top = Math.max(...other, 0.01);
  return { low, high: other.map((c, i) => (c / top) * 0.85 + low[i] * 0.1) as Light };
}

export interface Aurora {
  draw(levels: Levels, look: { width: number; height: number; night: string; accent: string; glow: string; time: number }): void;
  dispose(): void;
}

/** Widest the curtains are drawn. */
const SMALL = 720;

/** Null where WebGL 2 is missing. */
export function createAurora(canvas: HTMLCanvasElement): Aurora | null {
  const gl = canvas.getContext("webgl2", { alpha: false, antialias: false, depth: false, powerPreference: "low-power" });
  if (!gl) return null;

  const build = (source: string) => {
    const program = gl.createProgram();
    for (const [kind, text] of [
      [gl.VERTEX_SHADER, VERTEX],
      [gl.FRAGMENT_SHADER, source],
    ] as const) {
      const shader = gl.createShader(kind)!;
      gl.shaderSource(shader, text);
      gl.compileShader(shader);
      gl.attachShader(program, shader);
      gl.deleteShader(shader);
    }
    gl.linkProgram(program);
    if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
      if (!gl.isContextLost()) console.error("aurora", gl.getProgramInfoLog(program));
      gl.deleteProgram(program);
      return null;
    }
    const places = new Map<string, WebGLUniformLocation | null>();
    const place = (name: string) => {
      if (!places.has(name)) places.set(name, gl.getUniformLocation(program, name));
      return places.get(name)!;
    };
    return { program, place };
  };
  const curtains = build(CURTAINS);
  const scene = build(SCENE);
  if (!curtains || !scene) return null;

  const texture = (wrap: number) => {
    const made = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, made);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, wrap);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, wrap);
    return made;
  };
  const noise = texture(gl.REPEAT);
  // The same sky every time.
  let seed = 7;
  const grains = Uint8Array.from({ length: 256 * 256 }, () => (seed = (seed * 48271) % 2147483647) & 255);
  gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1);
  gl.texImage2D(gl.TEXTURE_2D, 0, gl.R8, 256, 256, 0, gl.RED, gl.UNSIGNED_BYTE, grains);
  const small = texture(gl.CLAMP_TO_EDGE);
  const target = gl.createFramebuffer();
  gl.bindFramebuffer(gl.FRAMEBUFFER, target);
  gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, small, 0);
  const nothing = gl.createVertexArray();
  gl.bindVertexArray(nothing);
  let held = "";

  return {
    draw({ bands, bass, middle, treble }, { width, height, night, accent, glow, time }) {
      if (!width || !height || gl.isContextLost()) return;
      if (canvas.width !== width) canvas.width = width;
      if (canvas.height !== height) canvas.height = height;
      const w = Math.min(SMALL, width);
      const h = Math.max(1, Math.round((w * height * 0.73) / width));
      if (held !== `${w}x${h}`) {
        held = `${w}x${h}`;
        gl.bindTexture(gl.TEXTURE_2D, small);
        gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, w, h, 0, gl.RGBA, gl.UNSIGNED_BYTE, null);
      }
      const { low, high } = auroraColors(accent, glow);

      gl.bindFramebuffer(gl.FRAMEBUFFER, target);
      gl.viewport(0, 0, w, h);
      gl.useProgram(curtains.program);
      gl.bindTexture(gl.TEXTURE_2D, noise);
      gl.uniform2f(curtains.place("size"), w, h);
      gl.uniform1f(curtains.place("time"), time);
      gl.uniform3fv(curtains.place("low"), low);
      gl.uniform3fv(curtains.place("high"), high);
      gl.uniform1f(curtains.place("bass"), bass);
      gl.uniform1f(curtains.place("middle"), middle);
      gl.uniform1f(curtains.place("treble"), treble);
      gl.uniform1fv(curtains.place("bands"), bands);
      gl.drawArrays(gl.TRIANGLES, 0, 3);

      gl.bindFramebuffer(gl.FRAMEBUFFER, null);
      gl.viewport(0, 0, width, height);
      gl.useProgram(scene.program);
      gl.bindTexture(gl.TEXTURE_2D, small);
      gl.uniform2f(scene.place("size"), width, height);
      gl.uniform1f(scene.place("time"), time);
      gl.uniform3fv(scene.place("night"), toLight(night));
      gl.uniform3fv(scene.place("low"), low);
      gl.uniform1f(scene.place("bass"), bass);
      gl.uniform1f(scene.place("treble"), treble);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
    },
    dispose() {
      for (const { program } of [curtains, scene]) gl.deleteProgram(program);
      for (const made of [noise, small]) gl.deleteTexture(made);
      gl.deleteFramebuffer(target);
      gl.deleteVertexArray(nothing);
    },
  };
}
