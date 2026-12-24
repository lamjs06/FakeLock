import React from "react";
import { AbsoluteFill, Audio, Easing, Sequence, interpolate, staticFile, useCurrentFrame, useVideoConfig } from "remotion";
import { Video } from "@remotion/media";

// PlayIsland 2.0. One take: the island on an empty stage, the camera flies into the album cover, the cover is the lock screen,
// and the lock screen folds up into the island again. Wide (no limit) and tall (under 60 s). 60 fps.
// The takes come from rust/src/promo.rs, the music from promo/music3.py. Render with --public-dir <the folder of the takes>.
export const FPS = 60;
const STAGE = "#F5F5F7", INK = "#1D1D1F", QUIET = "#6E6E73";
// the app draws its own text with this font too
const FONT = '"SF Pro Display", "Segoe UI Variable Display", "Segoe UI", sans-serif';
const c = { extrapolateLeft: "clamp", extrapolateRight: "clamp" } as const;
const OUT = Easing.bezier(0.16, 1, 0.3, 1), MOVE = Easing.bezier(0.6, 0, 0.1, 1);

type Line = [from: number, to: number, text: string, sub?: string];
/** a frame on the stage (w, h, corner), the part of the take in it (middle x, y and width), and how it is turned */
type Pose = { w: number; h: number; r: number; x: number; y: number; v: number; ry?: number; rx?: number };
type Key = [from: number, to: number, pose: Pose];
type Cut = { take: string; lock: number; rate: number; end: number; size: number; lineY: number; full: Pose; keys: Key[]; lines: Line[]; music: string };

const Words: React.FC<{ line: Line; size: number; y: number }> = ({ line: [from, to, text, sub], size, y }) => {
  const f = useCurrentFrame(), a = from * FPS, b = to * FPS; if (f < a - 1 || f > b + 20) return null;
  const go = interpolate(f, [b, b + 18], [0, 1], { ...c, easing: Easing.in(Easing.cubic) });
  const part = (i: number): React.CSSProperties => { const t = from === 0 ? 1 : interpolate(f, [a + i * 4, a + i * 4 + 40], [0, 1], { ...c, easing: OUT }); return { display: "inline-block", whiteSpace: "pre", opacity: t, translate: `0 ${(1 - t) * 0.42}em`, filter: t < 1 ? `blur(${(1 - t) * 12}px)` : undefined }; };
  return (
    <div style={{ position: "absolute", left: 0, right: 0, top: y, textAlign: "center", fontFamily: FONT, color: INK, opacity: 1 - go, translate: `0 ${-go * 16}px`, filter: go > 0 ? `blur(${go * 10}px)` : undefined }}>
      <div style={{ fontSize: size, fontWeight: 600, letterSpacing: "-0.022em", lineHeight: 1.12 }}>{text.split(" ").map((w, i) => <span key={i} style={part(i)}>{w + " "}</span>)}</div>
      {sub ? <div style={{ ...part(5), fontSize: size * 0.44, fontWeight: 500, color: QUIET, marginTop: size * 0.12 }}>{sub}</div> : null}
    </div>
  );
};

const poseAt = (cut: Cut, t: number): Required<Pose> => {
  let p: Required<Pose> = { ry: 0, rx: 0, ...cut.full };
  for (const [a, b, to] of cut.keys) { if (t <= a) break; const k = interpolate(t, [a, b], [0, 1], { ...c, easing: MOVE }), q = { ry: 0, rx: 0, ...to }; p = Object.fromEntries(Object.entries(p).map(([n, v]) => [n, v + (q[n as keyof Pose]! - v) * k])) as Required<Pose>; }
  return p;
};

const LockStage: React.FC<{ cut: Cut }> = ({ cut }) => {
  const f = useCurrentFrame(), { width: W, height: H } = useVideoConfig(); const t = (f / FPS) * cut.rate; const p = poseAt(cut, t); const k = p.w / p.v, q = { w: 3840 * k, h: 2160 * k };
  const left = Math.min(0, Math.max(p.w - q.w, p.w / 2 - p.x * k)), top = Math.min(0, Math.max(p.h - q.h, p.h / 2 - p.y * k));
  const [a, b] = cut.keys[cut.keys.length - 1]; const dark = interpolate(t, [a + (b - a) * 0.3, a + (b - a) * 0.62], [0, 1], c), open = interpolate(p.w / W, [0.8, 1], [1, 0], c);
  const cy = H * 0.42 + (H * 0.5 - H * 0.42) * interpolate(t, [cut.keys[0][0], cut.keys[0][1]], [1, 0], { ...c, easing: MOVE });
  return (
    <AbsoluteFill style={{ perspective: 2600, perspectiveOrigin: `50% ${cy}px`, opacity: interpolate(f, [0, 14], [0, 1], c) }}>
      <AbsoluteFill style={{ background: STAGE }} />
      <div style={{ position: "absolute", left: (W - p.w) / 2, top: cy - p.h / 2, width: p.w, height: p.h, borderRadius: p.r, overflow: "hidden", background: "black", transform: `rotateX(${p.rx}deg) rotateY(${p.ry}deg)`, boxShadow: `0 ${p.w * 0.035}px ${p.w * 0.075}px rgba(0,0,0,${0.26 * open * (1 - dark)}), 0 ${p.w * 0.006}px ${p.w * 0.016}px rgba(0,0,0,${0.16 * open * (1 - dark)})` }}>
        <Video src={staticFile("lock.mp4")} muted playbackRate={cut.rate} style={{ position: "absolute", left, top, width: q.w, height: q.h, maxWidth: "none" }} />
        <AbsoluteFill style={{ background: "black", opacity: dark }} />
      </div>
    </AbsoluteFill>
  );
};

const Film: React.FC<{ cut: Cut }> = ({ cut }) => {
  const { height: H, durationInFrames } = useVideoConfig(); const from = Math.round(cut.lock * FPS); const done = cut.lock + cut.keys[cut.keys.length - 1][1] / cut.rate; const y = H * 0.42 + 85 + H * 0.045;
  return (
    <AbsoluteFill style={{ background: STAGE }}>
      <Audio src={staticFile(cut.music)} />
      <Sequence durationInFrames={from + 16}><Video src={staticFile(`${cut.take}.mp4`)} muted style={{ width: "100%", height: "100%" }} /></Sequence>
      <Sequence from={from} durationInFrames={durationInFrames - from} premountFor={90}><LockStage cut={cut} /></Sequence>
      {cut.lines.map((l) => <Words key={l[0]} line={l} size={cut.size} y={cut.lineY} />)}
      <Words line={[done - 0.1, 999, "PlayIsland", "Free and open source for Windows."]} size={cut.size * 1.5} y={y} />
      <Sequence from={Math.round((done + 0.9) * FPS)}><Link y={y + cut.size * 3} size={cut.size * 0.46} /></Sequence>
    </AbsoluteFill>
  );
};
const Link: React.FC<{ y: number; size: number }> = ({ y, size }) => { const t = interpolate(useCurrentFrame(), [0, 36], [0, 1], { ...c, easing: OUT }); return <div style={{ position: "absolute", width: "100%", top: y, textAlign: "center", fontFamily: FONT, fontSize: size, fontWeight: 500, color: "#0066CC", opacity: t, translate: `0 ${(1 - t) * 14}px` }}>github.com/lamjs06/PlayIsland</div>; };

// times inside `keys` are seconds of the lock take, all others are seconds of the film
const D = { w: 1440, h: 810, r: 34 }, T = { w: 940, h: 900, r: 56 }, S = { w: 1000, h: 562.5, r: 28 }, PILL = { w: 331, h: 170, r: 85, x: 1920, y: 1080, v: 3840 };
const WIDE: Cut = {
  take: "isle_L", lock: 43.85, rate: 1, end: 72.5, size: 82, lineY: 900, music: "wide.wav", full: { w: 1920, h: 1080, r: 0, x: 1933, y: 1080, v: 1780 },
  keys: [[0.25, 2.1, { ...D, x: 1920, y: 1080, v: 3840 }], [2.6, 4.0, { ...D, x: 2310, y: 1140, v: 1240 }], [5.7, 7.2, { ...D, x: 1920, y: 1410, v: 2560 }], [12.9, 14.4, { ...D, x: 1920, y: 420, v: 1500 }], [15.5, 16.7, { ...D, x: 1920, y: 1080, v: 3840, ry: -24, rx: 9 }], [16.5, 18.3, { ...D, x: 1920, y: 320, v: 1140 }], [21.4, 22.8, PILL]],
  lines: [[0, 2.3, "This is Windows."], [2.7, 4.9, "Now with an island."], [5.4, 8.1, "Your music."], [8.6, 12.0, "Every word."], [12.9, 15.8, "Glass you can hold."], [16.3, 18.7, "Your files."], [19.2, 23.6, "Your AI, at work."], [24.1, 27.4, "Your buds."], [28.8, 32.7, "Your time."], [33.2, 35.9, "Your screen, recorded."], [36.4, 39.0, "Your codes. One click."], [39.5, 42.4, "All in one island."],
    [45.4, 46.9, "Now lock it."], [47.3, 49.6, "Real liquid glass."], [51.4, 56.4, "Everything, at a glance."], [57.4, 59.2, "Even the time is glass."], [59.7, 61.3, "One lock screen."], [61.9, 65.2, "It knows your face.", "For looks, not for security."]],
};
const TALL: Cut = {
  take: "isle_P", lock: 33.85, rate: 1.12, end: 59, size: 88, lineY: 1330, music: "tall.wav", full: { w: 1080, h: 1920, r: 0, x: 1933, y: 1080, v: 1001 },
  keys: [[0.25, 2.1, { ...T, x: 1920, y: 1080, v: 2250 }], [2.6, 4.0, { ...T, x: 2320, y: 1130, v: 760 }], [5.7, 7.2, { ...T, x: 1920, y: 1410, v: 1500 }], [12.9, 14.4, { ...T, x: 1920, y: 420, v: 1180 }], [15.5, 16.7, { ...S, x: 1920, y: 1080, v: 3840, ry: -20, rx: 8 }], [16.5, 18.3, { ...T, x: 1920, y: 420, v: 1130 }], [21.4, 22.8, PILL]],
  lines: [[0, 1.8, "This is Windows."], [2.1, 3.7, "Now with an island."], [4.2, 6.2, "Your music."], [6.6, 9.0, "Every word."], [9.7, 12.5, "Glass you can hold."], [12.9, 14.7, "Your files."], [15.2, 18.5, "Your AI, at work."], [19.0, 21.4, "Your buds."], [22.6, 25.9, "Your time."], [26.3, 28.8, "Your codes."], [29.3, 32.3, "All in one island."],
    [35.3, 36.5, "Now lock it."], [36.9, 38.9, "Real liquid glass."], [40.5, 45.0, "All at a glance."], [46.0, 47.5, "Even the time is glass."], [48.0, 49.2, "One lock screen."], [49.8, 52.7, "It knows your face.", "For looks, not for security."]],
};
export const WIDE_FRAMES = WIDE.end * FPS, TALL_FRAMES = TALL.end * FPS;
export const Wide: React.FC = () => <Film cut={WIDE} />;
export const Tall: React.FC = () => <Film cut={TALL} />;
