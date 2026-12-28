/*
 * The landing page's live hero: a scene plays on a screen, and six lights around it light the room.
 *
 * Every scene draws on one canvas and the lights sample that canvas, the way the app samples the desktop. The page is
 * complete without this script: index.html shows a still of the first frame with its colours.
 */
(() => {
"use strict";

const WIDTH = 640, HEIGHT = 360, TURN = Math.PI * 2;
const FIRST_FRAME = 4, SCENE_SECONDS = 10;
const RIDE_SPEED = 6, RIDE_LOOP = 63;
// The ride's resolution, step by step. After the last step the flat ride takes over.
const RIDE_SCALES = [1, 0.7, 0.5];
// A frame may take 33 ms at 30 frames a second. Step down early, but keep the last step as long as it is fluid.
const SLOW_FRAME_MS = [20, 20, 30], FRAMES_TO_JUDGE = 8;
const ROOM_COLOR = "#0a0b15", IDLE_LIGHT = [120, 84, 52];

const room = document.querySelector(".hero");
const demo = room.querySelector(".demo");
const canvas = demo.querySelector(".monitor canvas");
const scene = canvas.getContext("2d");
const wallCanvas = room.querySelector(".wall");
const wall = wallCanvas.getContext("2d");
const copy = room.querySelector(".copy");
const spill = document.querySelector(".spill");
const syncButton = demo.querySelector(".sync");
const sceneButtons = [...demo.querySelectorAll("[data-scene]")];

// Positions and names follow MainView::show_demo in crates/lightmime-gui/src/view.rs.
const lights = [...demo.querySelectorAll(".lamps li")].map((element) => ({
    element,
    x: Number(element.style.getPropertyValue("--x")),
    y: Number(element.style.getPropertyValue("--y")),
    rgb: [0, 0, 0],
    synced: 1,
}));

// The app also shrinks the screen to 64 × 36 before it samples.
const frame = Object.assign(document.createElement("canvas"), { width: 64, height: 36 }).getContext("2d", { willReadFrequently: true });
wallCanvas.width = WIDTH;
wallCanvas.height = HEIGHT;

/* Drawing helpers */

const clamp = (value, low, high) => Math.min(high, Math.max(low, value));
const wrap = (value, length) => ((value % length) + length) % length;

/** The same pseudo-random number in 0..1 for the same input, so things keep their shape between frames. */
function hash(n) {
    const value = Math.sin(n * 127.1) * 43758.5453;
    return value - Math.floor(value);
}

function gradient(x0, y0, x1, y1, stops) {
    const result = scene.createLinearGradient(x0, y0, x1, y1);
    for (const [offset, color] of stops) result.addColorStop(offset, color);
    return result;
}

function rect(color, x, y, width, height) {
    scene.fillStyle = color;
    scene.fillRect(x, y, width, height);
}

function polygon(color, ...points) {
    scene.fillStyle = color;
    scene.beginPath();
    for (const [x, y] of points) scene.lineTo(x, y);
    scene.fill();
}

/** Adds light to the picture; `color` is "r g b". */
function glow(x, y, radius, color, alpha) {
    const light = scene.createRadialGradient(x, y, 0, x, y, radius);
    light.addColorStop(0, `rgb(${color} / ${alpha})`);
    light.addColorStop(0.4, `rgb(${color} / ${alpha * 0.35})`);
    light.addColorStop(1, `rgb(${color} / 0)`);
    scene.globalCompositeOperation = "lighter";
    rect(light, x - radius, y - radius, radius * 2, radius * 2);
    scene.globalCompositeOperation = "source-over";
}

function ridge(base, height, shift, color) {
    const points = [[0, HEIGHT]];
    for (let x = 0; x <= WIDTH; x += 4) {
        const u = (x + shift) / 100;
        points.push([x, base - height * (0.5 + 0.3 * Math.sin(u) + 0.15 * Math.sin(u * 2.3 + 1) + 0.05 * Math.sin(u * 7.1))]);
    }
    polygon(color, ...points, [WIDTH, HEIGHT]);
}

/** Mirrors a strip of the picture that starts at `top` below the line `y`. */
function reflect(y, top, height, squash = 1) {
    scene.save();
    scene.translate(0, y);
    scene.scale(1, -squash);
    scene.drawImage(canvas, 0, top, WIDTH, height, 0, -height, WIDTH, height);
    scene.restore();
}

/* The mine cart ride: snow (0..18), a tunnel (..32), a lava cave (..57), a tunnel (..63), and the snow again. */

const RIDE_SHADER = `
precision highp float;
uniform vec2 R; uniform float S, T; // resolution, distance along the track, seconds
const float LOOP = 63.;
vec3 halo;
float h1(float n) { return fract(sin(n * 91.17) * 43758.5); }
float h3(vec3 p) { p = fract(p * .3183 + .1); p *= 17.; return fract(p.x * p.y * p.z * (p.x + p.y + p.z)); }
float noise(vec3 p) {
    vec3 i = floor(p), f = fract(p); f = f * f * (3. - 2. * f);
    return mix(mix(mix(h3(i), h3(i + vec3(1,0,0)), f.x), mix(h3(i + vec3(0,1,0)), h3(i + vec3(1,1,0)), f.x), f.y),
               mix(mix(h3(i + vec3(0,0,1)), h3(i + vec3(1,0,1)), f.x), mix(h3(i + vec3(0,1,1)), h3(i + vec3(1,1,1)), f.x), f.y), f.z);
}
// The curves repeat with the loop, so the ride has no seam.
vec2 path(float z) { float a = z * 6.28318 / LOOP; return vec2(1.7 * sin(a * 2.) + .7 * sin(a * 5.), .45 * sin(a * 3.)); }
float from(float z, float c) { return mod(z - c + LOOP * .5, LOOP) - LOOP * .5; }
float bore(vec2 q) { return length(vec2(q.x, max(q.y - 1.4, 0.))) - 1.75; }
// Lanterns hang left, crystals stand right, in turn.
vec4 lamp(float id) { float side = mod(id, 2.) < .5 ? -1. : 1.; return vec4(side * 1.12, side < 0. ? 2.05 : .95, (id + .5) * 3.9375, side); }
vec3 lampColor(float side) { return side < 0. ? vec3(1., .5, .12) : vec3(.18, .35, 1.); }
vec3 fall(float id) { float side = mod(id, 2.) < .5 ? -1. : 1.; return vec3(side * (3.6 + 1.4 * h1(mod(id, 10.))), 0., (id + .5) * 6.3); }
bool inTunnel(float m) { return (m > 18. && m < 32.) || m > 57.; }

// Distance and material: 1 rock, 2 snow, 3 lava, 4 wood, 5 steel, 6 tree, 7 lantern, 8 crystal.
vec2 map(vec3 p) {
    vec3 q = vec3(p.xy - path(p.z), p.z);
    float m = mod(p.z, LOOP), slab = min(abs(from(p.z, 25.)) - 7., abs(from(p.z, 60.)) - 3.), cave = abs(from(p.z, 44.5)) - 12.5;
    vec2 r = vec2(1e3, 1.);
    float shell = -(length((q.xy - vec2(0., .5)) * vec2(.85, 1.15)) - 7.);
    float rock = min(max(-bore(q.xy), slab), max(shell, cave - .5));
    if (rock < 1.2) rock -= .75 * noise(p * vec3(.9, .9, .9)) * smoothstep(0., .6, abs(q.x) + q.y - .3) + .16 * noise(p * 3.7) - .3;
    r.x = max(rock, (q.y - 13. + abs(q.x) * .75) * .75);
    bool lava = cave < 0.;
    if (lava) {
        float d = q.y + 1.2 - .12 * noise(vec3(q.xz * .8, T * .5));
        if (d < r.x) r = vec2(d, 3.);
        float id = floor(p.z / 6.3); vec3 f = fall(id);
        // Ends below the roof, or its glow shows in the sky above the mountain.
        d = max(length(q.xz - f.xz) - .42 - .1 * noise(vec3(q.x * 3., q.y * 1.2 + T * 5., q.z * 3.)), q.y - 7.);
        halo += vec3(1., .28, .04) * .022 * exp(-max(d, 0.) * 1.3);
        if (d < r.x) r = vec2(d * .8, 3.);
        d = max(abs(q.x) - 1.25 - .25 * noise(p * 1.5), q.y);
        if (d < r.x) r = vec2(d, 1.);
    } else {
        float open = smoothstep(1.6, 7., abs(q.x));
        float d = q.y - (slab > 0. ? open * 1.6 + .3 * noise(vec3(p.xz * .7, 0.)) * smoothstep(1.1, 2., abs(q.x)) : 0.);
        if (d < r.x) r = vec2(d * .85, slab > 0. ? 2. : 1.);
    }
    if (slab > 1.4 && !lava) {
        float id = floor(p.z / 2.1), side = sign(q.x), k = h1(mod(id, 30.) + side * 40.), height = 2.8 + 2.2 * k;
        vec3 t = vec3(q.x - side * (3.2 + 3. * h1(k * 77.)), q.y - .2, p.z - (id + .5) * 2.1);
        float cone = (length(t.xz) - .95 * (1. - t.y / height) - .22 * (1. - fract(t.y * 1.6)) + .1) * .62;
        cone = max(cone, max(t.y - height, .35 - t.y));
        if (cone < r.x) r = vec2(cone, 6.);
    }
    if (slab < .3) {
        float id = floor(p.z / 3.9375); vec4 l = lamp(id); float dz = p.z - l.z;
        float frame = max(abs(bore(q.xy) + .06) - .13, abs(dz + 1.2) - .14);
        if (frame < r.x) r = vec2(frame, 4.);
        vec3 v = vec3(q.xy - l.xy, dz);
        float d = l.w < 0. ? length(max(abs(v) - vec3(.06, .1, .06), 0.)) - .03 : (dot(abs(v), vec3(.9, .36, .9)) - .24) * .8;
        halo += lampColor(l.w) * .022 * exp(-max(d, 0.) * 2.4);
        if (d < r.x) r = vec2(d, l.w < 0. ? 7. : 8.);
    }
    vec2 rail = abs(vec2(abs(q.x) - .6, q.y - .12)) - vec2(.035, .06);
    float d = length(max(rail, 0.)) + min(max(rail.x, rail.y), 0.);
    if (d < r.x) r = vec2(d, 5.);
    vec3 tie = abs(vec3(q.x, q.y - .02, mod(p.z, .7875) - .39)) - vec3(.9, .05, .11);
    d = length(max(tie, 0.)) + min(max(tie.x, max(tie.y, tie.z)), 0.);
    if (d < r.x) r = vec2(d, 4.);
    return r;
}
vec3 normal(vec3 p) {
    vec2 e = vec2(.012, -.012);
    return normalize(e.xyy * map(p + e.xyy).x + e.yyx * map(p + e.yyx).x + e.yxy * map(p + e.yxy).x + e.xxx * map(p + e.xxx).x);
}
vec3 sky(vec3 d) {
    vec3 c = mix(vec3(.3, .66, 1.), vec3(.0, .1, .7), clamp(d.y * 2.1 + .1, 0., 1.));
    return c + vec3(1., .6, .35) * .7 * pow(max(dot(d, normalize(vec3(.55, .28, 1.))), 0.), 24.);
}
vec3 fogColor(float z) {
    float m = mod(z, LOOP);
    vec3 snow = vec3(.2, .52, 1.), dark = vec3(.03, .02, .06), hot = vec3(.3, .025, .008);
    if (m < 18.) return snow;
    if (m < 32.) return mix(dark, hot * .5, smoothstep(26., 32., m));
    if (m < 57.) return hot;
    return mix(dark, snow, smoothstep(59., 63., m));
}
vec3 molten(vec3 p, float speed) {
    float n = noise(p * vec3(1.6, .5, 1.6) + vec3(0., speed * T, T * .2)) * .65 + noise(p * vec3(4., 1.5, 4.) + vec3(0., speed * T * 1.6, 0.)) * .35;
    return mix(vec3(.55, .02, 0.), mix(vec3(1.5, .3, .02), vec3(2.2, 1.3, .35), smoothstep(.5, .8, n)), smoothstep(.3, .56, n)) * mix(.45, 1., smoothstep(.28, .5, n));
}
void main() {
    vec2 uv = (gl_FragCoord.xy - .5 * R) / R.y;
    vec2 here = path(S), ahead = path(S + 4.);
    vec3 o = vec3(here + vec2(0., 1.35 + .02 * sin(T * 19.)), S), f = normalize(vec3(ahead + vec2(0., 1.2), S + 4.) - o);
    float roll = -.06 * (path(S + 6.).x - 2. * path(S + 3.).x + here.x);
    vec3 side = normalize(cross(vec3(sin(roll), cos(roll), 0.), f)), up = cross(f, side);
    vec3 d = normalize(uv.x * side + uv.y * up + .72 * f);
    float t = .05; vec2 hit = vec2(1.); vec3 p = o; halo = vec3(0.);
    for (int i = 0; i < 90; i++) {
        p = o + d * t; hit = map(p);
        if (hit.x < .002 * t + .001 || t > 42.) break;
        t += min(hit.x * .8, 1.6);
    }
    vec3 glow = halo, c;
    float home = mod(S, LOOP);
    if (t > 42.) c = home > 18. && mod(p.z, LOOP) > 18. && mod(p.z, LOOP) < 57. ? fogColor(p.z) : sky(d);
    else {
        vec3 n = normal(p), q = vec3(p.xy - path(p.z), p.z); float m = mod(p.z, LOOP), id = hit.y;
        float grain = noise(p * 5.);
        vec3 base = vec3(.27, .22, .33) * (.55 + .7 * grain);
        if (id > 1.5) base = vec3(.9, .95, 1.);
        if (id > 3.5) base = vec3(.36, .19, .09) * (.6 + .6 * noise(p * vec3(3., 14., 3.)));
        if (id > 4.5) base = vec3(.5, .54, .62);
        if (id > 5.5) base = mix(vec3(.03, .2, .19), vec3(.95, .98, 1.), smoothstep(.35, .62, fract((q.y - .2) * 1.6) * .6 + .3 * grain + .25 * n.y));
        float occ = clamp(map(p + n * .35).x / .35, .25, 1.);
        vec3 light;
        // From the snow, the far side of the mountain is mountain too, not the cave inside it.
        bool outside = m < 18.2 || m > 62.8 || (home < 18.2 && (q.y > 7. || (m < 32. && (abs(q.x) > 2.8 || q.y > 4.2))));
        if (outside) {
            if (id < 1.5) base = mix(vec3(.2, .28, .45) * (.6 + .6 * grain), vec3(.95, .98, 1.), smoothstep(5.5, 8., q.y + 2. * grain));
            light = vec3(.8, .72, .7) * max(dot(n, normalize(vec3(.55, .6, -.35))), 0.) + vec3(.06, .3, .95) * (.6 + .4 * n.y) * occ;
        } else if (m > 32. && m < 57.7) {
            base = id < 1.5 ? vec3(.3, .16, .17) * (.25 + 1.1 * grain) : base;
            light = vec3(1.1, .13, .015) * (.5 - .5 * n.y) * occ * exp(-max(q.y, 0.) * .16);
            for (int i = -1; i <= 1; i++) { vec3 l = fall(floor(p.z / 6.3) + float(i)); l.y = clamp(q.y, 0., 3.); vec3 v = l - q; float r2 = dot(v, v); light += vec3(2.4, .5, .05) * max(dot(n, normalize(v)) * .7 + .3, 0.) * 2.2 / (1. + r2 * .5) * occ; }
        } else {
            light = vec3(.05, .045, .1) * occ;
            // Daylight and lava light reach a little way in from each mouth.
            light += vec3(.35, .75, 1.4) * occ * (exp(-(m - 18.) * .8) * step(m, 40.) + exp(-(63. - m) * .7));
            light += vec3(1.7, .35, .04) * occ * (exp(-max(32. - m, 0.) * .32) * step(m, 40.) + exp(-max(m - 57., 0.) * .7) * step(40., m));
            for (int i = -1; i <= 1; i++) { vec4 l = lamp(floor(p.z / 3.9375) + float(i)); vec3 v = l.xyz - q; float r2 = dot(v, v); light += lampColor(l.w) * 3.4 * max(dot(n, normalize(v)) * .75 + .25, 0.) / (.5 + r2 * 1.1); }
        }
        c = base * light;
        if (id > 4.5 && id < 5.5) c += light * .5 * pow(max(dot(reflect(d, n), normalize(vec3(0., .5, 1.))), 0.), 8.);
        if (id > 2.5 && id < 3.5) c = molten(q.y < -.9 ? q.xzy * vec3(1., 1., 1.) * vec3(.7, 1.4, .7) : q, q.y < -.9 ? .25 : 2.6);
        if (id > 6.5) c = id < 7.5 ? vec3(3., 1.9, .7) : vec3(.7, 1.1, 3.) * (.7 + .5 * n.y);
        c = mix(c, outside ? vec3(.2, .52, 1.) : fogColor(p.z), 1. - exp(-t * t * (outside ? .0011 : .0016)));
    }
    c += glow;
    c = c * (1. + c * .15) / (1. + c * .75);
    c = max(mix(vec3(dot(c, vec3(.2126, .7152, .0722))), c, 1.3), 0.);
    gl_FragColor = vec4(pow(clamp(c, 0., 1.), vec3(.4545)), 1.);
}
`;

/** The ride in real depth. Returns null without fast WebGL; `rideFlat` takes over then. */
function createRideShader() {
    const surface = Object.assign(document.createElement("canvas"), { width: WIDTH, height: HEIGHT });
    const gl = surface.getContext("webgl2", { antialias: false, failIfMajorPerformanceCaveat: true });
    if (!gl) return null;
    const program = gl.createProgram();
    const sources = [
        [gl.VERTEX_SHADER, "attribute vec2 corner; void main() { gl_Position = vec4(corner, 0., 1.); }"],
        [gl.FRAGMENT_SHADER, RIDE_SHADER],
    ];
    for (const [type, source] of sources) {
        const shader = gl.createShader(type);
        gl.shaderSource(shader, source);
        gl.compileShader(shader);
        gl.attachShader(program, shader);
    }
    gl.bindAttribLocation(program, 0, "corner");
    gl.linkProgram(program);

    // With this extension the driver compiles in the background; asking for the result early would block the page.
    const parallel = gl.getExtension("KHR_parallel_shader_compile");
    let uniforms = null, failed = false, firstFrame = null;
    function resize(scale) {
        surface.width = Math.round(WIDTH * scale);
        surface.height = Math.round(HEIGHT * scale);
        gl.viewport(0, 0, surface.width, surface.height);
        gl.uniform2f(uniforms.size, surface.width, surface.height);
    }
    function finish() {
        if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
            failed = true;
            return;
        }
        gl.useProgram(program);
        gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
        gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
        gl.enableVertexAttribArray(0);
        gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);
        uniforms = { size: gl.getUniformLocation(program, "R"), distance: gl.getUniformLocation(program, "S"), time: gl.getUniformLocation(program, "T") };
        resize(1);
        // The GPU does the rest of its preparation for the first frame. Reading that frame too early would block the
        // page, so draw one that nobody sees and wait for it.
        gl.drawArrays(gl.TRIANGLES, 0, 3);
        firstFrame = gl.fenceSync(gl.SYNC_GPU_COMMANDS_COMPLETE, 0);
        gl.flush();
    }
    return {
        surface,
        resize,
        /** True when `draw` no longer has to wait, or when it can only fail. */
        ready() {
            if (failed || gl.isContextLost()) return true;
            if (!firstFrame) {
                if (parallel && !gl.getProgramParameter(program, parallel.COMPLETION_STATUS_KHR)) return false;
                finish();
                return failed;
            }
            return gl.clientWaitSync(firstFrame, 0, 0) !== gl.TIMEOUT_EXPIRED;
        },
        /** False when the ride cannot be drawn this way, for example after the GPU was reset. */
        draw(distance, time) {
            if (failed || gl.isContextLost()) return false;
            gl.uniform1f(uniforms.distance, distance);
            // Keeps the number small, where GPU floats are still precise.
            gl.uniform1f(uniforms.time, time % 600);
            gl.drawArrays(gl.TRIANGLES, 0, 3);
            return true;
        },
    };
}
let rideShader = null;

let rideScale = 0, rideTimes = [];

/** Makes the ride lighter when it is too slow here. It never goes back up, or the picture would keep changing. */
function judgeRide(milliseconds) {
    rideTimes.push(milliseconds);
    if (rideTimes.length < FRAMES_TO_JUDGE) return;
    // The median, so one hiccup elsewhere in the browser does not count.
    const typical = rideTimes.sort((a, b) => a - b)[FRAMES_TO_JUDGE / 2];
    rideTimes = [];
    if (typical <= SLOW_FRAME_MS[rideScale]) return;
    rideScale++;
    if (rideScale < RIDE_SCALES.length) rideShader.resize(RIDE_SCALES[rideScale]);
    else rideShader = null;
}

function embers(time, count) {
    for (let i = 0; i < count; i++) {
        const x = wrap(hash(i) * WIDTH + 30 * Math.sin(time * 2 + i), WIDTH);
        const y = HEIGHT - (hash(i + 9) * HEIGHT + time * (50 + 60 * hash(i + 4))) % HEIGHT;
        rect(`rgb(255 ${140 + 100 * hash(i)} 50 / 0.9)`, x, y, 2.2, 2.2);
    }
}

function snowfall(time, centerX, centerY, nearest = 0) {
    scene.fillStyle = "rgb(255 255 255 / 0.85)";
    for (let i = 0; i < 70; i++) {
        const depth = 0.5 + wrap(hash(i) * 7 - time * 5, 7);
        if (depth < nearest) continue;
        scene.beginPath();
        scene.arc(centerX + (hash(i + 50) * 8 - 4) * 260 / depth, centerY + (hash(i + 90) * 5 - 3.6) * 260 / depth, 1 + 2.4 / depth, 0, TURN);
        scene.fill();
    }
}

function rideInDepth(time) {
    const distance = wrap((time - FIRST_FRAME) * RIDE_SPEED, RIDE_LOOP);
    if (!rideShader?.draw(distance, time)) return false;
    scene.drawImage(rideShader.surface, 0, 0, WIDTH, HEIGHT);
    if (distance < 17 || distance > 62) snowfall(time, WIDTH / 2, 165);
    if (distance > 32 && distance < 57) embers(time, 45);
    return true;
}

/** The ride for browsers without fast WebGL: flat shapes in perspective. */
function rideFlat(time) {
    const distance = wrap((time - FIRST_FRAME) * RIDE_SPEED, RIDE_LOOP), travelled = time * RIDE_SPEED;
    const centerX = WIDTH / 2 + 46 * Math.sin(time * 0.8);
    const centerY = 158 + 3 * Math.sin(time * 9) + 6 * Math.sin(time * 1.3);
    const project = (x, y, depth) => [centerX + x * 260 / depth, centerY + y * 260 / depth];
    const face = (color, depth, ...points) => polygon(color, ...points.map(([x, y]) => project(x, y, depth)));

    function archPath(depth, scale = 1) {
        const radius = 1.6 * scale * 260 / depth, [, floor] = project(0, 1, depth), [, spring] = project(0, -0.5, depth);
        scene.beginPath();
        scene.moveTo(centerX - radius, floor);
        scene.lineTo(centerX - radius, spring);
        scene.arc(centerX, spring, radius, Math.PI, 0);
        scene.lineTo(centerX + radius, floor);
        scene.closePath();
    }

    /** Calls `put(depth, id, side)` for things along the track, far to near; an id stays the same while it approaches. */
    function along(step, near, far, put) {
        const offset = travelled % step, first = Math.floor(travelled / step);
        for (let i = Math.ceil(30 / step); i > 0; i--) {
            const depth = i * step - offset, id = first + i;
            if (depth > Math.max(0.5, near) && depth < far) put(depth, id, id % 2 ? 1 : -1);
        }
    }

    const paint = {
        snow(near, far) {
            rect(gradient(0, 0, 0, centerY + 20, [[0, "#0a6fe8"], [0.6, "#58baff"], [1, "#d8f3ff"]]), 0, 0, WIDTH, HEIGHT);
            ridge(centerY + 12, 95, 40, "#9fd0f5");
            ridge(centerY + 14, 60, 420, "#d9efff");
            rect(gradient(0, centerY, 0, HEIGHT, [[0, "#f4fbff"], [1, "#8cc8ff"]]), 0, centerY + 8, WIDTH, HEIGHT);
            if (far < 30) {
                face("#5b7fae", far, [-9, 1], [-4, -4.5], [0.5, -8], [5, -4], [9, 1]);
                face("#eef8ff", far, [-4, -4.5], [0.5, -8], [5, -4], [2.4, -4.6], [0.8, -3.6], [-1.4, -4.8]);
            }
            along(1.5, near, far, (depth, id, side) => {
                const x = side * (2.6 + 2.6 * hash(id)), size = 1.5 + hash(id + 7);
                for (let tier = 0; tier < 3; tier++) {
                    const base = 1 - tier * 0.55 * size, half = (0.75 - tier * 0.18) * size;
                    face("#175a6b", depth, [x - half, base], [x, base - size], [x + half, base]);
                    face("#f6fcff", depth, [x - half / 2, base - size / 2], [x, base - size], [x + half / 2, base - size / 2], [x, base - size * 0.38]);
                }
            });
            snowfall(time, centerX, centerY, near);
        },
        tunnel(near, far, next) {
            const heat = next === "lava" ? Math.max(0, 1 - far / 12) : 0;
            const daylight = next === "snow" ? Math.max(0, 1 - far / 12) : 0;
            const rock = (depth, shade) => {
                const light = shade / (1 + depth * 0.13);
                return `rgb(${(62 + 130 * heat + 20 * daylight) * light} ${(44 + 10 * heat + 70 * daylight) * light} ${(78 - 50 * heat + 110 * daylight) * light})`;
            };
            rect(rock(0.4, 1), 0, 0, WIDTH, HEIGHT);
            const offset = travelled % 1, first = Math.floor(travelled);
            for (let i = 0; i < 26; i++) {
                const depth = i - offset + 0.01;
                if (depth < Math.max(0.4, near) || depth > far) continue;
                const timber = (first + i) % 4 === 0;
                if (timber) {
                    const light = 1 / (1 + depth * 0.12);
                    archPath(depth, 1.02);
                    scene.fillStyle = `rgb(${120 * light} ${72 * light} ${38 * light})`;
                    scene.fill();
                }
                archPath(depth, timber ? 0.9 : 1);
                scene.fillStyle = rock(depth, 0.8 + 0.35 * hash(first + i));
                scene.fill();
            }
            polygon("#1d1626", [centerX, centerY], project(-1.6, 1, 0.5), project(1.6, 1, 0.5));
            // Lanterns on the left, crystals on the right.
            along(2.5, near, far, (depth, id, side) => {
                const [x, y] = project(side * 1.35, -0.45, depth), size = 34 / depth, lantern = side < 0;
                glow(x, y, Math.min(420, 520 / depth), lantern ? "255 170 50" : "60 110 255", 0.85);
                if (lantern) {
                    rect("#ffe9ae", x - size * 0.5, y - size * 0.7, size, size * 1.4);
                    return;
                }
                for (const [shift, height] of [[-0.6, 0.9], [0, 1.5], [0.6, 1]]) {
                    polygon("#b9d0ff", [x + (shift - 0.3) * size, y + size * 0.7], [x + shift * size, y - height * size], [x + (shift + 0.3) * size, y + size * 0.7]);
                }
            });
        },
        lava(near, far) {
            rect(gradient(0, 0, 0, centerY + 10, [[0, "#3a0612"], [0.6, "#8c1410"], [1, "#ff5a14"]]), 0, 0, WIDTH, HEIGHT);
            // Higher and wider than the view, so the cave's end wall never shows an edge.
            face("#3b0a14", far, [-60, 1.2], [-60, -40], [60, -40], [60, 1.2]);
            rect(gradient(0, centerY, 0, HEIGHT, [[0, "#ffd34d"], [0.25, "#ff7a12"], [1, "#e02a06"]]), 0, project(0, 1.2, far)[1], WIDTH, HEIGHT);
            along(4, near, far, (depth, id, side) => {
                const [x, foot] = project(side * (2.7 + hash(id)), 1.3, depth), width = 230 / depth, left = x - width / 2;
                glow(x, foot - 120 / depth, Math.min(480, 1100 / depth), "255 90 10", 0.75);
                rect(gradient(left, 0, left + width, 0, [[0, "#e03408"], [0.3, "#ffa51f"], [0.5, "#fff0a0"], [0.7, "#ffa51f"], [1, "#e03408"]]), left, 0, width, foot);
            });
            along(1.7, near, far, (depth, id, side) => {
                const x = side * (0.8 + 4 * hash(id + 3));
                polygon("#26050d", [project(x - 0.6, 0, depth)[0], -5], [project(x + 0.6, 0, depth)[0], -5], project(x, -1.9 - hash(id), depth));
            });
            polygon("#2a0c12", [centerX - 4, centerY + 4], [centerX + 4, centerY + 4], project(1.5, 1, 0.5), project(-1.5, 1, 0.5));
            embers(time, 45);
        },
    };

    // Each stretch shows the next one through its arch, so the new light arrives before the cart does.
    const stretches = [["snow", 18], ["tunnel", 32], ["lava", 57], ["tunnel", RIDE_LOOP]];
    function stretch(index, near, deeper) {
        const [kind, end] = stretches[index % 4], [next] = stretches[(index + 1) % 4];
        const far = end + RIDE_LOOP * Math.floor(index / 4) - distance;
        paint[kind](near, far, next);
        if (!deeper || far > 30) return;
        scene.save();
        archPath(Math.max(0.25, far));
        scene.clip();
        stretch(index + 1, far, deeper - 1);
        scene.restore();
    }
    stretch(stretches.findIndex(([, end]) => distance < end), 0, 2);

    along(0.8, 0, 22, (depth) => polygon("#3a2418", project(-0.85, 1, depth), project(0.85, 1, depth), project(0.85, 1, depth + 0.2), project(-0.85, 1, depth + 0.2)));
    for (const x of [-0.6, 0.6]) {
        polygon("#a9b3c9", project(x - 0.04, 0.96, 24), project(x + 0.04, 0.96, 24), project(x + 0.05, 0.96, 0.8), project(x - 0.05, 0.96, 0.8));
    }
}

function sparks(time, centerX) {
    scene.globalCompositeOperation = "lighter";
    scene.lineCap = "round";
    for (const side of [-1, 1]) {
        const burst = Math.sin(time * 2.1 + side * 1.4);
        if (burst < 0.15) continue;
        for (let i = 0; i < 22; i++) {
            const life = (time * 2.6 + hash(i + side * 31)) % 1, speed = 60 + 130 * hash(i + 5 + side), angle = 0.15 + hash(i + 17);
            const x = centerX + side * (165 + Math.cos(angle) * speed * life);
            const y = 330 - Math.sin(angle) * speed * life + 130 * life * life;
            scene.strokeStyle = `rgb(255 ${220 - 120 * life} ${130 - 110 * life} / ${(1 - life) * burst})`;
            scene.lineWidth = 2.2 * (1 - life) + 0.4;
            scene.beginPath();
            scene.moveTo(x, y);
            scene.lineTo(x - side * Math.cos(angle) * 9, y + Math.sin(angle) * 9 - 6 * life);
            scene.stroke();
        }
    }
    scene.globalCompositeOperation = "source-over";
    scene.lineCap = "butt";
}

function cart(time) {
    const tilt = 4 * Math.sin(time * 5), centerX = WIDTH / 2 + 6 * Math.sin(time * 0.8);
    sparks(time, centerX);
    // Each side of the cart catches the light from its own side.
    const [left, right] = [lights[1], lights[5]].map(({ rgb }) => rgb.map(Math.round).join(" "));
    const lit = (share, metal) => gradient(centerX - 185, 0, centerX + 185, 0, [
        [0, `color-mix(in srgb, rgb(${left}) ${share}%, ${metal})`],
        [0.5, metal],
        [1, `color-mix(in srgb, rgb(${right}) ${share}%, ${metal})`],
    ]);
    polygon(lit(35, "#1c1e2b"), [centerX - 150, 312 + tilt], [centerX + 150, 312 - tilt], [centerX + 185, HEIGHT], [centerX - 185, HEIGHT]);
    polygon(lit(65, "#5b627a"), [centerX - 158, 304 + tilt], [centerX + 158, 304 - tilt], [centerX + 160, 315 - tilt], [centerX - 160, 315 + tilt]);
    scene.fillStyle = lit(60, "#8b93ab");
    for (let rivet = -3; rivet <= 3; rivet++) {
        scene.beginPath();
        scene.arc(centerX + rivet * 46, 332 - tilt * rivet / 3, 4, 0, TURN);
        scene.fill();
    }
}

/* Scenes */

const NEON = ["255 45 140", "30 200 255", "130 80 255", "255 110 40", "40 255 190"];
const STREET = 270;

function cityRow(time, { speed, step, seed, color, near }) {
    const scroll = time * speed, first = Math.floor(scroll / step) - 2;
    for (let id = first; id < first + WIDTH / step + 5; id++) {
        const x = id * step - scroll, width = step * 0.86, height = 110 + 130 * hash(id + seed), top = STREET - height;
        rect(color, x, top, width, height);
        for (let pane = 0; pane < 40; pane++) {
            if (hash(id * 41 + pane + seed) < 0.55) continue;
            const paneX = x + 6 + (pane % 5) * (width - 12) / 5, paneY = top + 10 + Math.floor(pane / 5) * 20;
            rect(`rgb(255 214 150 / ${near ? 0.55 : 0.3})`, paneX, paneY, near ? 9 : 4, near ? 7 : 4);
        }
        if (!near) continue;
        const sign = NEON[wrap(id, NEON.length)], center = x + width / 2;
        glow(center, top + 50, 190, sign, 0.75);
        rect(`rgb(${sign})`, center - 9, top + 14, 18, 84);
        for (let letter = 0; letter < 4; letter++) rect("rgb(255 255 255 / 0.8)", center - 5, top + 21 + letter * 19, 10, 11);
    }
}

const scenes = {
    ride(time) {
        if (!rideInDepth(time)) rideFlat(time);
        cart(time);
    },
    city(time) {
        rect(gradient(0, 0, 0, STREET, [[0, "#0a0a2c"], [1, "#4a1a6b"]]), 0, 0, WIDTH, HEIGHT);
        cityRow(time, { speed: 14, step: 70, seed: 0, color: "#17143a", near: false });
        cityRow(time, { speed: 48, step: 150, seed: 50, color: "#0b0a1e", near: true });
        // A wet street: the city mirrored, then dimmed.
        reflect(STREET, 180, 90);
        rect("rgb(8 8 28 / 0.35)", 0, STREET, WIDTH, HEIGHT - STREET);
        scene.strokeStyle = "rgb(190 210 255 / 0.22)";
        scene.lineWidth = 1;
        scene.beginPath();
        for (let drop = 0; drop < 90; drop++) {
            const x = hash(drop) * 700, y = (hash(drop + 99) * 400 + time * 620) % 400 - 20;
            scene.moveTo(x, y);
            scene.lineTo(x - 4, y + 18);
        }
        scene.stroke();
    },
    aurora(time) {
        rect(gradient(0, 0, 0, HEIGHT, [[0, "#050a24"], [1, "#0d3450"]]), 0, 0, WIDTH, HEIGHT);
        for (let star = 0; star < 90; star++) {
            rect(`rgb(255 255 255 / ${0.35 + 0.35 * Math.sin(time * 2 + star)})`, hash(star) * WIDTH, hash(star + 200) * 230, 1.4, 1.4);
        }
        scene.globalCompositeOperation = "lighter";
        for (let band = 0; band < 2; band++) {
            for (let x = 0; x < WIDTH; x += 4) {
                const u = x / WIDTH, foot = 190 - band * 45 + 34 * Math.sin(u * 5 + time * 0.5 + band * 2) + 12 * Math.sin(u * 13 - time * 0.8);
                const strength = 0.3 + 0.7 * Math.pow(0.5 + 0.5 * Math.sin(u * 7 - time * 0.9 + band * 2.4), 1.4);
                const hue = 150 + 75 * Math.sin(u * 3 + time * 0.3 + band) + band * 50;
                const curtain = gradient(0, foot - 190, 0, foot + 25, [
                    [0, `hsl(${hue + 60} 90% 55% / 0)`],
                    [0.75, `hsl(${hue} 90% 50% / ${0.65 * strength})`],
                    [1, `hsl(${hue} 90% 60% / 0)`],
                ]);
                rect(curtain, x, foot - 190, 4, 215);
            }
        }
        scene.globalCompositeOperation = "source-over";
        ridge(300, 85, 150, "#0b2440");
        rect("#0d3a55", 0, 300, WIDTH, 60);
        scene.globalAlpha = 0.6;
        reflect(300, 60, 240);
        scene.globalAlpha = 1;
    },
};

/* Lights */

/** The average colour of the picture near a light, a little more saturated, like the app's default. */
function sample({ x, y }) {
    const { data } = frame.getImageData(Math.round(clamp(x * 64 - 8, 0, 48)), Math.round(clamp(y * 36 - 6, 0, 24)), 16, 12);
    const sum = [0, 0, 0];
    for (let i = 0; i < data.length; i += 4) for (let channel = 0; channel < 3; channel++) sum[channel] += data[i + channel];
    const average = sum.map((value) => value / (data.length / 4));
    const luma = 0.2126 * average[0] + 0.7152 * average[1] + 0.0722 * average[2];
    return average.map((value) => clamp(luma + (value - luma) * 1.5, 0, 255));
}

// Where the lights and the copy are, in wall canvas pixels.
let layout = { spots: [], radius: 0, stretch: 1, copyEdge: 0 };
function measure() {
    const bounds = room.getBoundingClientRect(), scaleX = WIDTH / bounds.width, scaleY = HEIGHT / bounds.height;
    const copyBounds = copy.getBoundingClientRect(), demoBounds = demo.getBoundingClientRect();
    layout = {
        spots: lights.map(({ element }) => {
            const lamp = element.getBoundingClientRect();
            return [(lamp.x + lamp.width / 2 - bounds.x) * scaleX, (lamp.y + lamp.height / 2 - bounds.y) * scaleY];
        }),
        radius: Math.min(260, 430 * scaleX),
        stretch: scaleY / scaleX,
        // On a narrow screen the copy is above the demo and needs no shade.
        copyEdge: demoBounds.x > copyBounds.right ? (copyBounds.right - bounds.x) * scaleX * 1.15 : 0,
    };
}

function paintLight(light, index, rgb) {
    const color = rgb.map(Math.round).join(" ");
    // The dots and the headline show the hue at full strength; only the wall dims with the scene.
    const strength = Math.max(1, 235 / Math.max(1, ...rgb));
    const vivid = rgb.map((value) => Math.round(value * strength)).join(" ");
    light.element.style.setProperty("--color", `rgb(${vivid})`);
    room.style.setProperty(`--light-${index}`, `color-mix(in oklab, rgb(${vivid}) 72%, white)`);
    spill.style.setProperty(`--light-${index}`, `rgb(${vivid})`);

    const { radius } = layout, halo = wall.createRadialGradient(0, 0, 0, 0, 0, radius);
    for (const [offset, alpha] of [[0, 0.6], [0.25, 0.3], [0.55, 0.1], [1, 0]]) halo.addColorStop(offset, `rgb(${color} / ${alpha})`);
    wall.save();
    wall.translate(...layout.spots[index]);
    wall.scale(1, layout.stretch);
    wall.fillStyle = halo;
    wall.fillRect(-radius, -radius, radius * 2, radius * 2);
    wall.restore();
}

/* The running demo */

const state = {
    scene: "ride",
    time: FIRST_FRAME,
    playing: !matchMedia("(prefers-reduced-motion: reduce)").matches,
    synced: true,
    syncChangedAt: -Infinity,
    // While stopped, drawing goes on until here, so a wipe or a new scene can finish.
    settledAt: 0,
    chosen: false,
    pointer: null,
    visible: true,
    lastFrameAt: 0,
};

/** Draws one frame. With `elapsed` 0 the lights jump to their colours instead of moving there. */
function draw(elapsed, now) {
    scenes[state.scene](state.time);
    if (state.pointer) {
        glow(...state.pointer, 170, "255 255 255", 0.95);
        glow(...state.pointer, 260, "90 160 255", 0.7);
    }
    frame.drawImage(canvas, 0, 0, 64, 36);

    wall.globalCompositeOperation = "source-over";
    wall.fillStyle = ROOM_COLOR;
    wall.fillRect(0, 0, WIDTH, HEIGHT);
    wall.globalCompositeOperation = "lighter";
    for (const [index, light] of lights.entries()) {
        const target = sample(light), step = elapsed ? 1 - Math.pow(0.3, elapsed * 10) : 1;
        light.rgb = light.rgb.map((value, channel) => value + step * (target[channel] - value));
        // Starting and stopping cross the room from left to right, as in the app.
        if (now - state.syncChangedAt > light.x * 700) light.synced += (Number(state.synced) - light.synced) * (elapsed ? 0.2 : 1);
        paintLight(light, index, light.rgb.map((value, channel) => value * light.synced + IDLE_LIGHT[channel] * (1 - light.synced)));
    }
    if (!layout.copyEdge) return;
    // Keeps the copy readable when a bright scene lights the wall behind it.
    const shade = wall.createLinearGradient(0, 0, layout.copyEdge, 0);
    for (const [offset, alpha] of [[0, 0.6], [0.85, 0.5], [1, 0]]) shade.addColorStop(offset, `rgb(10 11 21 / ${alpha})`);
    wall.globalCompositeOperation = "source-over";
    wall.fillStyle = shade;
    wall.fillRect(0, 0, layout.copyEdge, HEIGHT);
}

function select(name) {
    state.scene = name;
    state.settledAt = performance.now() + 2000;
    for (const button of sceneButtons) button.setAttribute("aria-pressed", button.dataset.scene === name);
}

function nextScene() {
    const names = Object.keys(scenes);
    state.time = FIRST_FRAME;
    select(names[(names.indexOf(state.scene) + 1) % names.length]);
}

function loop(now) {
    requestAnimationFrame(loop);
    // About 30 frames a second, like the app.
    if (!state.visible || now - state.lastFrameAt < 31) return;
    const elapsed = Math.min(0.1, (now - state.lastFrameAt) / 1000);
    state.lastFrameAt = now;
    if (state.playing) {
        state.time += elapsed;
        if (!state.chosen && state.time > FIRST_FRAME + SCENE_SECONDS) nextScene();
    } else if (now > state.settledAt && !state.pointer) {
        return;
    }
    const startedAt = performance.now();
    draw(elapsed, now);
    // The lights read the picture back, so this includes the GPU's time.
    if (rideShader && state.scene === "ride") judgeRide(performance.now() - startedAt);
}

const labelSync = () => { syncButton.textContent = state.playing ? "Stop sync" : "Start sync"; };

function start() {
    if (rideShader && !rideShader.ready()) {
        requestAnimationFrame(start);
        return;
    }
    for (const button of sceneButtons) {
        button.addEventListener("click", () => {
            state.chosen = true;
            select(button.dataset.scene);
        });
    }
    syncButton.addEventListener("click", () => {
        state.playing = !state.playing;
        state.synced = state.playing;
        state.syncChangedAt = performance.now();
        state.settledAt = state.syncChangedAt + 2500;
        labelSync();
    });
    canvas.addEventListener("pointermove", (event) => {
        state.pointer = [event.offsetX / canvas.clientWidth * WIDTH, event.offsetY / canvas.clientHeight * HEIGHT];
    });
    canvas.addEventListener("pointerleave", () => {
        state.pointer = null;
        state.settledAt = performance.now() + 1500;
    });
    new IntersectionObserver(([entry]) => { state.visible = entry.isIntersecting; }).observe(room);
    // The loop can run before the observer's first report, so the layout must be known here already.
    measure();
    draw(0, performance.now());
    new ResizeObserver(() => {
        measure();
        draw(0, performance.now());
    }).observe(room);
    labelSync();
    demo.classList.add("ready");
    requestAnimationFrame(loop);
}

// After the first paint, so the shader never delays the page's text.
requestAnimationFrame(() => setTimeout(() => {
    rideShader = createRideShader();
    start();
}));
})();
