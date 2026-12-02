import React from "react";
import { AbsoluteFill, interpolate, Sequence, Series, staticFile, useCurrentFrame } from "remotion";
import { Audio, Video } from "@remotion/media";
import { c, FONT, IN_OUT, Notch, NotchClip, OUT, useLayout } from "./common";
import { Field, Hello } from "./PromoC";

// Promo C v2: colour fields, a wall of every notch animation, then the FakeLock lock screen (Win+L, Face ID,
// setup, unlocks). 1680 frames = 56 s = 28 bars at 120 BPM.
const TILES = ["quiet", "perf", "custom", "silent", "ring", "charge", "wifi", "vpn", "copied", "caps",
  "buds", "volume", "bright", "shot", "phone", "agent", "approve", "usage", "download", "low"];

// all 20 activities at once on a tilted wall, each tile starting at its flash, staggered
export const Wall: React.FC = () => {
  const f = useCurrentFrame(); const L = useLayout();
  const tw = L.P ? 470 : 420, th = (tw * 320) / 1440, cols = L.P ? 2 : 4;
  return (
    <AbsoluteFill style={{ background: "#F5F5F7", perspective: 2400, justifyContent: "center", alignItems: "center", overflow: "hidden" }}>
      <div style={{
        display: "grid", gridTemplateColumns: `repeat(${cols}, ${tw}px)`, gap: 26, marginTop: L.P ? 260 : 170,
        transform: `rotateX(${interpolate(f, [0, 180], [22, 12], { ...c, easing: IN_OUT })}deg) rotateZ(-3deg)`,
        scale: interpolate(f, [0, 180], [1.0, 1.08], c),
      }}>
        {TILES.map((t, i) => (
          <div key={t} style={{
            width: tw, height: th, borderRadius: 18, overflow: "hidden", boxShadow: "0 18px 40px rgba(0,0,0,0.16)",
            opacity: interpolate(f, [i * 2, i * 2 + 10], [0, 1], c),
            translate: interpolate(f, [i * 2, i * 2 + 18], ["0px 40px", "0px 0px"], { ...c, easing: OUT }),
          }}>
            <Sequence from={i * 2} layout="none"><NotchClip src={`t_${t}.mp4`} w={tw} /></Sequence>
          </div>
        ))}
      </div>
      <div style={{ position: "absolute", top: L.P ? 150 : 70, fontFamily: FONT, fontSize: L.P ? 84 : 96, letterSpacing: -3, color: "#111", textAlign: "center", maxWidth: L.W - 80,
        opacity: interpolate(f, [4, 16], [0, 1], c), scale: interpolate(f, [4, 18], [1.12, 1], { ...c, easing: OUT }) }}>
        <span style={{ fontWeight: 300 }}>And </span><span style={{ fontWeight: 600 }}>everything else.</span>
      </div>
    </AbsoluteFill>
  );
};

export const LockTitle: React.FC = () => {
  const f = useCurrentFrame(); const L = useLayout();
  return (
    <AbsoluteFill style={{ background: "#0B0B0D", alignItems: "center" }}>
      <Notch w={interpolate(f, [0, 16], [220, 420], { ...c, easing: OUT })} h={interpolate(f, [0, 14], [0, 110], { ...c, easing: OUT })} color="#000" />
      <div style={{ position: "absolute", top: L.top(440), fontFamily: FONT, fontSize: L.fs(130), letterSpacing: -5, color: "white",
        opacity: interpolate(f, [8, 20], [0, 1], c), scale: interpolate(f, [8, 22], [1.15, 1], { ...c, easing: OUT }) }}>
        <span style={{ fontWeight: 300 }}>Now, </span><span style={{ fontWeight: 600 }}>lock it.</span>
      </div>
    </AbsoluteFill>
  );
};

// the real lock screen, full frame, with a small label
export const Screen: React.FC<{ src: string; rate: number; label: string }> = ({ src, rate, label }) => {
  const f = useCurrentFrame(); const L = useLayout();
  // portrait: the 16:9 screen as a framed card, label under it
  if (L.P) return (
    <AbsoluteFill style={{ background: "#0B0B0D", justifyContent: "center", alignItems: "center", gap: 60 }}>
      <div style={{ width: 1000, height: 562, borderRadius: 28, overflow: "hidden", boxShadow: "0 0 0 10px #1c1c22, 0 40px 120px rgba(0,0,0,0.6)" }}>
        <Video src={staticFile(src)} muted playbackRate={rate} style={{ width: 1000, height: 562 }} />
      </div>
      <div style={{ fontFamily: FONT, fontSize: 72, fontWeight: 600, color: "white", letterSpacing: -2, opacity: interpolate(f, [4, 14], [0, 1], c), translate: interpolate(f, [4, 18], ["0px 20px", "0px 0px"], { ...c, easing: OUT }) }}>{label}</div>
    </AbsoluteFill>
  );
  return (
    <AbsoluteFill style={{ background: "black" }}>
      <Video src={staticFile(src)} muted playbackRate={rate} style={{ width: "100%", height: "100%" }} />
      <div style={{
        position: "absolute", left: 70, bottom: 70, padding: "16px 30px", borderRadius: 40, background: "rgba(0,0,0,0.55)",
        fontFamily: FONT, fontSize: 40, fontWeight: 600, color: "white", letterSpacing: -0.5,
        opacity: interpolate(f, [4, 14], [0, 1], c), translate: interpolate(f, [4, 18], ["0px 20px", "0px 0px"], { ...c, easing: OUT }),
      }}>{label}</div>
    </AbsoluteFill>
  );
};

// Face ID close-up: the lock notch hanging from the top of the field, big word below
export const FaceField: React.FC<{ bg: string; src: string; rate: number; word: string; sub?: string; ink?: string }> = ({ bg, src, rate, word, sub, ink = "white" }) => {
  const f = useCurrentFrame(); const L = useLayout();
  const w = L.P ? 1080 : 1500, h = (w * 330) / 1000;
  return (
    <AbsoluteFill style={{ background: bg, alignItems: "center" }}>
      <div style={{ width: w, height: h, borderRadius: "0 0 40px 40px", overflow: "hidden", boxShadow: "0 30px 80px rgba(0,0,0,0.25)",
        translate: interpolate(f, [0, 12], ["0px -80px", "0px 0px"], { ...c, easing: OUT }) }}>
        <Video src={staticFile(src)} muted playbackRate={rate} style={{ width: w, height: h }} />
      </div>
      <div style={{ position: "absolute", top: L.P ? 760 : 640, fontFamily: FONT, fontSize: L.fs(200), fontWeight: 600, letterSpacing: -8, color: ink,
        scale: interpolate(f, [2, 14], [1.25, 1], { ...c, easing: OUT }), opacity: interpolate(f, [2, 8], [0, 1], c) }}>{word}</div>
      {sub && <div style={{ position: "absolute", top: L.P ? 960 : 890, fontFamily: FONT, fontSize: 44, textAlign: "center", maxWidth: L.W - 80, fontWeight: 300, color: ink, opacity: interpolate(f, [12, 24], [0, 0.85], c) }}>{sub}</div>}
    </AbsoluteFill>
  );
};

// Face ID setup: words on the left, the setup card (ticks fill all round) on the right
const Setup: React.FC = () => {
  const f = useCurrentFrame();
  return (
    <AbsoluteFill style={{ background: "#2F6BFF", flexDirection: "row", alignItems: "center", justifyContent: "center", gap: 120 }}>
      <div style={{ fontFamily: FONT, color: "white", opacity: interpolate(f, [2, 12], [0, 1], c), translate: interpolate(f, [2, 18], ["-40px 0px", "0px 0px"], { ...c, easing: OUT }) }}>
        <div style={{ fontSize: 150, fontWeight: 600, letterSpacing: -6, lineHeight: 1 }}>Face ID.</div>
        <div style={{ fontSize: 50, fontWeight: 300, marginTop: 24 }}>Set up in seconds.</div>
      </div>
      <div style={{ width: 720, height: 600, borderRadius: 36, overflow: "hidden", boxShadow: "0 40px 100px rgba(0,0,0,0.35)",
        scale: interpolate(f, [0, 16], [0.9, 1], { ...c, easing: OUT }), opacity: interpolate(f, [0, 8], [0, 1], c) }}>
        <Video src={staticFile("l_setup.mp4")} muted playbackRate={2.3} style={{ width: 720, height: 600 }} />
      </div>
    </AbsoluteFill>
  );
};

export const PROMO_C2_FRAMES = 1680;
export const PromoC2: React.FC = () => (
  <AbsoluteFill style={{ background: "white" }}>
    <Series>
      <Series.Sequence durationInFrames={60} name="Meet"><Hello /></Series.Sequence>
      <Series.Sequence durationInFrames={60} name="Quiet"><Field bg="#2F6BFF" clip="pw1_c.mp4" rate={1.22} word="Quiet." sub="Fn + Q" /></Series.Sequence>
      <Series.Sequence durationInFrames={60} name="Balance"><Field bg="#EDEDED" clip="pw2_c.mp4" rate={1.2} word="Balance." ink="#111" /></Series.Sequence>
      <Series.Sequence durationInFrames={60} name="Performance"><Field bg="#E8352B" clip="pw3_c.mp4" rate={1.25} word="Performance." /></Series.Sequence>
      <Series.Sequence durationInFrames={60} name="Custom"><Field bg="#8E44FF" clip="pw4_c.mp4" rate={1.25} word="Custom." /></Series.Sequence>
      <Series.Sequence durationInFrames={120} name="Music"><Field bg="#FF2D6F" clip="player_c.mp4" rate={2} word="Play." sub="Your music, one hover away." /></Series.Sequence>
      <Series.Sequence durationInFrames={120} name="Quick Share"><Field bg="#00B39B" clip="qs2_c.mp4" rate={1} word="Share." sub="Quick Share, with live progress." /></Series.Sequence>
      <Series.Sequence durationInFrames={120} name="Privacy"><Field bg="#FFB020" clip="rec_c.mp4" rate={3.5} word="Rec." sub="Mic or camera on? You'll know." ink="#111" /></Series.Sequence>
      <Series.Sequence durationInFrames={180} name="Everything"><Wall /></Series.Sequence>
      <Series.Sequence durationInFrames={60} name="Lock title"><LockTitle /></Series.Sequence>
      <Series.Sequence durationInFrames={90} name="Win+L"><Screen src="l_winl.mp4" rate={1} label="Win + L" /></Series.Sequence>
      <Series.Sequence durationInFrames={90} name="Not you"><FaceField bg="#E8352B" src="l_fail.mp4" rate={1} word="Not you." /></Series.Sequence>
      <Series.Sequence durationInFrames={120} name="You"><FaceField bg="#30D158" src="l_match.mp4" rate={1.75} word="You." sub="Face ID, on your webcam." ink="#111" /></Series.Sequence>
      <Series.Sequence durationInFrames={75} name="Swipe"><Screen src="l_swipe.mp4" rate={1} label="Unlocked" /></Series.Sequence>
      <Series.Sequence durationInFrames={150} name="Setup"><Setup /></Series.Sequence>
      <Series.Sequence durationInFrames={75} name="Password"><Screen src="l_pw.mp4" rate={1} label="Or just type." /></Series.Sequence>
      <Series.Sequence durationInFrames={180} name="End card"><Hello end /></Series.Sequence>
    </Series>
    <Audio src={staticFile("music_c2.wav")} />
  </AbsoluteFill>
);
