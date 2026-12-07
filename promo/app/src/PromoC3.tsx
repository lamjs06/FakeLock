import React from "react";
import { AbsoluteFill, Img, interpolate, Series, staticFile, useCurrentFrame } from "remotion";
import { Audio, Video } from "@remotion/media";
import { c, FONT, Notch, OUT, useLayout } from "./common";
import { Hello } from "./PromoC";
import { FaceField, LockTitle, Screen, Wall } from "./PromoC2";

// Promo C3: relaxed pacing, every animation left to finish. Clips c3_*.mp4 are 1760x600 notch boxes (notch hanging
// from the top) over a flat colour; shown full width. A scene that continues the one before passes drop={false}.
export const Field3: React.FC<{ bg: string; clip: string; word: string; sub?: string; ink?: string; drop?: boolean; rate?: number; zoom?: number }> = ({ bg, clip, word, sub, ink = "white", drop = true, rate = R, zoom = 1.6 }) => {
  const f = useCurrentFrame(); const L = useLayout(); const vw = L.P ? 1080 * zoom : 1920;
  return (
    <AbsoluteFill style={{ background: bg, alignItems: "center", overflow: "hidden" }}>
      <div style={{ translate: drop ? interpolate(f, [0, 12], ["0px -70px", "0px 0px"], { ...c, easing: OUT }) : "0px 0px" }}>
        <Video src={staticFile(clip)} muted playbackRate={rate} style={{ display: "block", width: vw, height: (vw * 600) / 1760 }} />
      </div>
      <div key={word} style={{ position: "absolute", top: L.P ? 820 : 720, fontFamily: FONT, fontSize: L.fs(170), fontWeight: 600, letterSpacing: -7, color: ink,
        scale: interpolate(f, [2, 16], [1.18, 1], { ...c, easing: OUT }), opacity: interpolate(f, [2, 10], [0, 1], c) }}>{word}</div>
      {sub && <div style={{ position: "absolute", top: L.P ? 1010 : 930, fontFamily: FONT, fontSize: 44, textAlign: "center", maxWidth: L.W - 100, fontWeight: 300, color: ink, opacity: interpolate(f, [12, 26], [0, 0.85], c) }}>{sub}</div>}
    </AbsoluteFill>
  );
};

// Face ID setup: words left, the setup card (four sides fill, spinner, circle, check) right, real speed
const Setup3: React.FC = () => {
  const f = useCurrentFrame(); const L = useLayout();
  return (
    <AbsoluteFill style={{ background: "#2F6BFF", flexDirection: L.P ? "column" : "row", alignItems: "center", justifyContent: "center", gap: L.P ? 70 : 120, textAlign: L.P ? "center" : "left" }}>
      <div style={{ fontFamily: FONT, color: "white", opacity: interpolate(f, [2, 12], [0, 1], c), translate: interpolate(f, [2, 18], ["-40px 0px", "0px 0px"], { ...c, easing: OUT }) }}>
        <div style={{ fontSize: 150, fontWeight: 600, letterSpacing: -6, lineHeight: 1 }}>Face ID.</div>
        <div style={{ fontSize: 50, fontWeight: 300, marginTop: 24 }}>Set up in seconds.</div>
      </div>
      <div style={{ width: 600, height: 760, borderRadius: 36, overflow: "hidden", boxShadow: "0 40px 100px rgba(0,0,0,0.35)",
        scale: interpolate(f, [0, 16], [0.92, 1], { ...c, easing: OUT }), opacity: interpolate(f, [0, 8], [0, 1], c) }}>
        <Video src={staticFile("c3_setup.mp4")} muted playbackRate={R} style={{ width: 600, height: 760 }} />
      </div>
    </AbsoluteFill>
  );
};

// pace: clips play at R; a scene lasts its clip's frames / R
const R = 1.25; const q = (frames: number) => Math.ceil(frames / R);
// closing card for GitHub, in the video's own language: white field, the notch dropping from the top,
// light + bold wordmark, black pills; the app icon is the notch itself on a white tile
export const AppIcon: React.FC<{ size: number }> = ({ size }) => (
  <svg width={size} height={size} viewBox="0 0 100 100">
    <rect x="1" y="1" width="98" height="98" rx="23" fill="white" stroke="#E4E4E8" strokeWidth="1.5" />
    <path d="M22 1 A7 7 0 0 1 29 8 V34 A12 12 0 0 0 41 46 H59 A12 12 0 0 0 71 34 V8 A7 7 0 0 1 78 1 Z" fill="#111" />
    <rect x="44" y="22" width="12" height="10" rx="2.2" fill="white" />
    <path d="M46.5 22 V18.5 A3.5 3.5 0 0 1 53.5 18.5" stroke="white" strokeWidth="2" fill="none" strokeLinecap="round" transform="translate(4.6 -1.6)" />
  </svg>
);
export const Chip: React.FC<{ t: string }> = ({ t }) => (
  <div style={{ padding: "12px 26px", borderRadius: 40, background: "#F0F0F2", color: "#111", fontSize: 30, fontWeight: 600 }}>{t}</div>
);
const EndCard3: React.FC = () => {
  const f = useCurrentFrame(); const L = useLayout();
  const up = (at: number) => ({ opacity: interpolate(f, [at, at + 12], [0, 1], c), translate: interpolate(f, [at, at + 20], ["0px 24px", "0px 0px"], { ...c, easing: OUT }) });
  const person = (src: string | null, name: string, at: number) => (
    <div style={{ display: "flex", alignItems: "center", gap: 14, ...up(at) }}>
      <div style={{ width: 64, height: 64, borderRadius: "50%", overflow: "hidden", background: "#111", display: "flex", alignItems: "center", justifyContent: "center" }}>
        {src ? <Img src={staticFile(src)} style={{ width: "100%", height: "100%", objectFit: "cover" }} /> :
          <svg width="34" height="34" viewBox="0 0 24 24"><path d="M12 2 L13.8 9.2 L21 12 L13.8 14.8 L12 22 L10.2 14.8 L3 12 L10.2 9.2 Z" fill="white" /></svg>}
      </div>
      <div style={{ fontSize: 30, fontWeight: 600, color: "#111" }}>{name}</div>
    </div>
  );
  return (
    <AbsoluteFill style={{ background: "white", alignItems: "center", fontFamily: FONT, color: "#111" }}>
      <Notch w={interpolate(f, [0, 16], [220, 520], { ...c, easing: OUT })} h={interpolate(f, [0, 14], [0, 140], { ...c, easing: OUT })} />
      <div style={{ position: "absolute", top: L.P ? 420 : 230, display: "flex", flexDirection: "column", alignItems: "center", gap: L.P ? 44 : 30, maxWidth: L.W - 80 }}>
        <div style={{ display: "flex", flexDirection: L.P ? "column" : "row", alignItems: "center", gap: 40, ...up(8) }}>
          <AppIcon size={L.P ? 220 : 150} />
          <div style={{ fontSize: 160, letterSpacing: -6, lineHeight: 1 }}><span style={{ fontWeight: 300 }}>Fake</span><span style={{ fontWeight: 600 }}>Lock</span></div>
        </div>
        <div style={{ fontSize: 52, fontWeight: 300, color: "#555", textAlign: "center", ...up(14) }}>Your PC, now with a notch.</div>
        <div style={{ display: "flex", flexWrap: "wrap", justifyContent: "center", gap: 16, ...up(20) }}><Chip t="Free" /><Chip t="Windows 10 / 11" /><Chip t="Lock screen · Face ID · Live activities" /></div>
        <div style={{ display: "flex", alignItems: "center", gap: 18, padding: "20px 40px", borderRadius: 60, background: "#111", color: "white", fontSize: 40, fontWeight: 600, marginTop: 10, ...up(28) }}>
          <svg width="42" height="42" viewBox="0 0 16 16"><path fill="white" d="M8 0C3.58 0 0 3.58 0 8c0 3.54 2.29 6.53 5.47 7.59.4.07.55-.17.55-.38 0-.19-.01-.82-.01-1.49-2.01.37-2.53-.49-2.69-.94-.09-.23-.48-.94-.82-1.13-.28-.15-.68-.52-.01-.53.63-.01 1.08.58 1.23.82.72 1.21 1.87.87 2.33.66.07-.52.28-.87.51-1.07-1.78-.2-3.64-.89-3.64-3.95 0-.87.31-1.59.82-2.15-.08-.2-.36-1.02.08-2.12 0 0 .67-.21 2.2.82.64-.18 1.32-.27 2-.27.68 0 1.36.09 2 .27 1.53-1.04 2.2-.82 2.2-.82.44 1.1.16 1.92.08 2.12.51.56.82 1.27.82 2.15 0 3.07-1.87 3.75-3.65 3.95.29.25.54.73.54 1.48 0 1.07-.01 1.93-.01 2.2 0 .21.15.46.55.38A8.013 8.013 0 0016 8c0-4.42-3.58-8-8-8z" /></svg>
          github.com/lamjs06
        </div>
        <div style={{ display: "flex", alignItems: "center", gap: 36, marginTop: 20 }}>
          <div style={{ fontSize: 28, color: "#888", ...up(36) }}>Made by</div>
          {person("c3_me.png", "lamjs06", 40)}
          {person(null, "Claude", 46)}
        </div>
      </div>
    </AbsoluteFill>
  );
};
const PINK = "#FF2D6F", SLATE = "#3E4A5C";
// [name, frames, element]; the durations equal each clip's length so nothing is cut
export const C3_SCENES: [string, number, React.ReactNode][] = [
  ["Meet", 45, <Hello />],
  ["Music", q(108), <Field3 bg={PINK} clip="c3_t_music.mp4" word="Music." sub="Right in the notch." />],
  ["Volume over music", q(102), <Field3 bg={PINK} clip="c3_t_volume.mp4" word="Louder." sub="Music steps aside, never hidden." drop={false} />],
  ["Power over music", q(111), <Field3 bg={PINK} clip="c3_t_power.mp4" word="Power." sub="Music steps aside, never hidden." drop={false} />],
  ["Player", q(167), <Field3 zoom={1.08} bg="#5E5CE6" clip="c3_player.mp4" word="Play." sub="Cover, progress and controls, one hover away." />],
  ["Quick Share", q(420), <Field3 zoom={1.25} bg="#00B39B" clip="c3_qs.mp4" word="Share." sub="Quick Share, from start to finish." />],
  ["Language", q(171), <Field3 bg="#FF9F0A" clip="c3_lang_zh.mp4" word="中文." sub="Your input language, at a glance." />],
  ["English", q(84), <Field3 bg="#0A84FF" clip="c3_lang_en.mp4" word="English." />],
  ["Quiet", q(93), <Field3 bg="#2F6BFF" clip="c3_quiet.mp4" word="Quiet." sub="Fn + Q" />],
  ["Balance", q(99), <Field3 bg="#EDEDED" clip="c3_balance.mp4" word="Balance." ink="#111" />],
  ["Performance", q(69), <Field3 bg="#E8352B" clip="c3_perf.mp4" word="Performance." />],
  ["Custom", q(96), <Field3 bg="#8E44FF" clip="c3_custom.mp4" word="Custom." />],
  ["Recording", q(156), <Field3 bg={SLATE} clip="c3_rec.mp4" word="Rec." sub="Mic or camera on? You'll know." />],
  ["Camera", q(102), <Field3 bg={SLATE} clip="c3_cam.mp4" word="Rec." sub="Mic or camera on? You'll know." drop={false} />],
  ["Saved", q(84), <Field3 bg={SLATE} clip="c3_saved.mp4" word="Saved." drop={false} />],
  ["Everything", 164, <Wall />],
  ["Lock title", 45, <LockTitle />],
  ["Win+L", q(90), <Screen src="l_winl.mp4" rate={R} label="Win + L" />],
  ["Not you", q(90), <FaceField bg="#E8352B" src="l_fail.mp4" rate={R} word="Not you." />],
  ["You", q(135), <FaceField bg="#30D158" src="c3_match.mp4" rate={R} word="You." sub="Face ID, on your webcam." ink="#111" />],
  ["Unlocked", q(75), <Screen src="l_swipe.mp4" rate={R} label="Unlocked" />],
  ["Setup", q(197), <Setup3 />],
  ["Password", q(75), <Screen src="l_pw.mp4" rate={R} label="Or just type." />],
  ["End card", 150, <EndCard3 />],
];
export const PROMO_C3_FRAMES = C3_SCENES.reduce((s, x) => s + x[1], 0);
export const PromoC3: React.FC = () => (
  <AbsoluteFill style={{ background: "white" }}>
    <Series>{C3_SCENES.map(([n, d, el]) => <Series.Sequence key={n} name={n} durationInFrames={d}>{el}</Series.Sequence>)}</Series>
    <Audio src={staticFile("music_c4.wav")} />
  </AbsoluteFill>
);
