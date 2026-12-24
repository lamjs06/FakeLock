import React from "react";
import { AbsoluteFill, interpolate, Series, staticFile, useCurrentFrame } from "remotion";
import { Audio, Video } from "@remotion/media";
import { c, FONT, Notch, OUT, useLayout } from "./common";
import { FaceField, LockTitle, Screen } from "./PromoC2";
import { AppIcon, Chip, Field3 } from "./PromoC3";

// Promo D: what's new. Same language as C3 (flat colour fields, the notch hanging from the top, one big word).
// Clips d_*.mp4 come from promo/assets6.py (notch takes 1760x600, lock / Settings full-screen crops).
const R = 1.25; const q = (frames: number) => Math.ceil(frames / R);
const up = (f: number, at: number) => ({ opacity: interpolate(f, [at, at + 12], [0, 1], c), translate: interpolate(f, [at, at + 20], ["0px 24px", "0px 0px"], { ...c, easing: OUT }) });

const Intro: React.FC = () => {
  const f = useCurrentFrame(); const L = useLayout();
  return (
    <AbsoluteFill style={{ background: "white", alignItems: "center" }}>
      <Notch w={interpolate(f, [0, 16], [220, 520], { ...c, easing: OUT })} h={interpolate(f, [0, 14], [0, 140], { ...c, easing: OUT })} />
      <div style={{ position: "absolute", top: L.top(430), fontFamily: FONT, fontSize: L.fs(130), letterSpacing: -5, color: "#111", textAlign: "center",
        opacity: interpolate(f, [10, 22], [0, 1], c), scale: interpolate(f, [10, 24], [1.15, 1], { ...c, easing: OUT }) }}>
        <span style={{ fontWeight: 300 }}>New in </span><span style={{ fontWeight: 600 }}>FakeLock.</span>
      </div>
    </AbsoluteFill>
  );
};

// a window or card on a field, words beside it (under it in portrait)
const Side: React.FC<{ bg: string; src: string; w: number; h: number; word: string; sub: string; radius?: number }> = ({ bg, src, w, h, word, sub, radius = 36 }) => {
  const f = useCurrentFrame(); const L = useLayout(); const k = L.P ? Math.min(1, 960 / w) : 1;
  return (
    <AbsoluteFill style={{ background: bg, flexDirection: L.P ? "column" : "row", alignItems: "center", justifyContent: "center", gap: L.P ? 70 : 110, textAlign: L.P ? "center" : "left" }}>
      <div style={{ fontFamily: FONT, color: "white", maxWidth: L.P ? 960 : 560, opacity: interpolate(f, [2, 12], [0, 1], c), translate: interpolate(f, [2, 18], [L.P ? "0px -30px" : "-40px 0px", "0px 0px"], { ...c, easing: OUT }) }}>
        <div style={{ fontSize: 140, fontWeight: 600, letterSpacing: -6, lineHeight: 1 }}>{word}</div>
        <div style={{ fontSize: 46, fontWeight: 300, marginTop: 24, opacity: 0.9 }}>{sub}</div>
      </div>
      <div style={{ width: w * k, height: h * k, borderRadius: radius, overflow: "hidden", boxShadow: "0 40px 100px rgba(0,0,0,0.35)", flexShrink: 0,
        scale: interpolate(f, [0, 16], [0.92, 1], { ...c, easing: OUT }), opacity: interpolate(f, [0, 8], [0, 1], c) }}>
        <Video src={staticFile(src)} muted playbackRate={R} style={{ display: "block", width: w * k, height: h * k }} />
      </div>
    </AbsoluteFill>
  );
};

const GH = "M8 0C3.58 0 0 3.58 0 8c0 3.54 2.29 6.53 5.47 7.59.4.07.55-.17.55-.38 0-.19-.01-.82-.01-1.49-2.01.37-2.53-.49-2.69-.94-.09-.23-.48-.94-.82-1.13-.28-.15-.68-.52-.01-.53.63-.01 1.08.58 1.23.82.72 1.21 1.87.87 2.33.66.07-.52.28-.87.51-1.07-1.78-.2-3.64-.89-3.64-3.95 0-.87.31-1.59.82-2.15-.08-.2-.36-1.02.08-2.12 0 0 .67-.21 2.2.82.64-.18 1.32-.27 2-.27.68 0 1.36.09 2 .27 1.53-1.04 2.2-.82 2.2-.82.44 1.1.16 1.92.08 2.12.51.56.82 1.27.82 2.15 0 3.07-1.87 3.75-3.65 3.95.29.25.54.73.54 1.48 0 1.07-.01 1.93-.01 2.2 0 .21.15.46.55.38A8.013 8.013 0 0016 8c0-4.42-3.58-8-8-8z";
// closing card: wordmark, the install call to action, where to get it (Releases -> FakeLock.exe)
const EndCardD: React.FC = () => {
  const f = useCurrentFrame(); const L = useLayout();
  const step = (n: string, t: React.ReactNode, at: number) => (
    <div style={{ display: "flex", alignItems: "center", gap: 16, fontSize: L.P ? 40 : 36, color: "#333", ...up(f, at) }}>
      <div style={{ width: 52, height: 52, borderRadius: "50%", background: "#111", color: "white", fontSize: 28, fontWeight: 600, display: "flex", alignItems: "center", justifyContent: "center" }}>{n}</div>{t}
    </div>
  );
  const pulse = 1 + 0.025 * Math.max(0, Math.sin(((f - 40) / 30) * Math.PI)) * (f > 40 ? 1 : 0);
  return (
    <AbsoluteFill style={{ background: "white", alignItems: "center", fontFamily: FONT, color: "#111" }}>
      <Notch w={interpolate(f, [0, 16], [220, 520], { ...c, easing: OUT })} h={interpolate(f, [0, 14], [0, 140], { ...c, easing: OUT })} />
      <div style={{ position: "absolute", top: L.P ? 330 : 250, display: "flex", flexDirection: "column", alignItems: "center", gap: L.P ? 46 : 44, maxWidth: L.W - 80 }}>
        <div style={{ display: "flex", flexDirection: L.P ? "column" : "row", alignItems: "center", gap: 40, ...up(f, 6) }}>
          <AppIcon size={L.P ? 200 : 140} />
          <div style={{ fontSize: 150, letterSpacing: -6, lineHeight: 1 }}><span style={{ fontWeight: 300 }}>Fake</span><span style={{ fontWeight: 600 }}>Lock</span></div>
        </div>
        <div style={{ display: "flex", flexWrap: "wrap", justifyContent: "center", gap: 16, ...up(f, 14) }}><Chip t="Free" /><Chip t="Open source" /><Chip t="Windows 10 / 11" /></div>
        <div style={{ display: "flex", alignItems: "center", gap: 20, padding: "26px 56px", borderRadius: 70, background: "#0A84FF", color: "white", fontSize: 54, fontWeight: 600, marginTop: 10, scale: pulse, boxShadow: "0 20px 50px rgba(10,132,255,0.35)", ...up(f, 22) }}>
          <svg width="50" height="50" viewBox="0 0 24 24"><path d="M12 3v12m0 0l-5-5m5 5l5-5M4 19h16" stroke="white" strokeWidth="2.6" fill="none" strokeLinecap="round" strokeLinejoin="round" /></svg>
          Install FakeLock
        </div>
        <div style={{ display: "flex", flexDirection: L.P ? "column" : "row", alignItems: "center", gap: L.P ? 26 : 50, marginTop: 10 }}>
          {step("1", <span style={{ display: "flex", alignItems: "center", gap: 12 }}><svg width="36" height="36" viewBox="0 0 16 16"><path fill="#111" d={GH} /></svg><b>github.com/lamjs06/PlayIsland</b></span>, 32)}
          {step("2", <span>Releases → <b>FakeLock.exe</b></span>, 40)}
          {step("3", <span>Run it. <b>Win + L.</b></span>, 48)}
        </div>
      </div>
    </AbsoluteFill>
  );
};

const PINK = "#FF2D6F", PURPLE = "#5E5CE6", ORANGE = "#FF9F0A", BLUE = "#0A84FF", LIGHT = "#EDEDED", SLATE = "#3E4A5C";
// [name, frames, element]; a scene lasts its clip's frames / R so nothing is cut
export const D_SCENES: [string, number, React.ReactNode][] = [
  ["Intro", 45, <Intro />],
  ["Lyrics", q(200), <Field3 rate={R} bg={PINK} clip="d_lyrics.mp4" word="Lyrics." sub="Sing along, right in the notch." />],
  ["Timer set", q(144), <Field3 rate={R} zoom={1.25} bg={PURPLE} clip="d_tset.mp4" word="Timer." sub="Spin the ruler to set it." />],
  ["Timer go", q(147), <Field3 rate={R} zoom={1.25} bg={PURPLE} clip="d_tgo.mp4" word="Go." sub="Pause or cancel, one click away." drop={false} />],
  ["Alert", q(171), <Field3 rate={R} bg={ORANGE} clip="d_alert.mp4" word="Time's up." sub="It rings until you stop it." />],
  ["Fn keys", q(126), <Field3 rate={R} bg={BLUE} clip="d_fn.mp4" word="Fn." sub="Your Fn keys, shown on the notch." />],
  ["Done tick", q(198), <Field3 rate={R} bg={LIGHT} ink="#111" clip="d_done.mp4" word="Done." sub="Anything new? The tick steps aside, then merges back." />],
  ["Privacy", q(210), <Field3 rate={R} bg={SLATE} clip="d_priv.mp4" word="Private." sub="A Mac-style notch, ears and all. The dot means mic or camera." />],
  ["Lock title", 45, <LockTitle />],
  ["Lock cards", q(268), <Screen src="d_lock.mp4" rate={R} label="Live activities, newest first" />],
  ["Not you", q(135), <FaceField bg="#E8352B" src="d_fail.mp4" rate={R} word="Not you." />],
  ["You", q(174), <FaceField bg="#30D158" src="d_match.mp4" rate={R} word="You." sub="The new Face ID. Faster, on your webcam." ink="#111" />],
  ["Setup", q(147), <Side bg="#2F6BFF" src="d_setup.mp4" w={600} h={736} word="Face ID." sub="Set up in seconds." />],
  ["Theme", q(199), <Side bg="#8E8E93" src="d_theme.mp4" w={1088} h={784} radius={18} word="Light or dark." sub="Settings follows your Windows theme." />],
  ["End card", 210, <EndCardD />],
];
export const PROMO_D_FRAMES = D_SCENES.reduce((s, x) => s + x[1], 0);
export const PromoD: React.FC = () => (
  <AbsoluteFill style={{ background: "white" }}>
    <Series>{D_SCENES.map(([n, d, el]) => <Series.Sequence key={n} name={n} durationInFrames={d}>{el}</Series.Sequence>)}</Series>
    <Audio src={staticFile("music_d.wav")} />
  </AbsoluteFill>
);
