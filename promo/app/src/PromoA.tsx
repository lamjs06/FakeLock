import React from "react";
import { AbsoluteFill, interpolate, Sequence, Series, staticFile, useCurrentFrame } from "remotion";
import { Audio, Video } from "@remotion/media";
import { c, Caption, FONT, IN_OUT, Notch, NotchClip, OUT } from "./common";

// Promo A "Paper": soft light studio, silver laptop, black notch. 1080 frames = 36 s = 18 bars at 120 BPM.
const BG = "#ECECEF", INK = "#111114";

// the notch drops from the top edge and the name types itself inside
const NotchOpen: React.FC<{ text: string; sub?: string }> = ({ text, sub }) => {
  const f = useCurrentFrame();
  const n = Math.round(interpolate(f, [26, 56], [0, text.length], c));
  return (
    <AbsoluteFill style={{ background: "#F7F7F9", alignItems: "center" }}>
      <Notch w={interpolate(f, [0, 22, 26, 56], [180, 260, 260, 660], { ...c, easing: OUT })} h={interpolate(f, [0, 22], [0, 170], { ...c, easing: OUT })}>
        <div style={{ fontFamily: FONT, fontSize: 92, color: "white", letterSpacing: -2, whiteSpace: "nowrap", marginTop: 6 }}>
          <span style={{ fontWeight: 300 }}>{text.slice(0, Math.min(n, 4))}</span><span style={{ fontWeight: 600 }}>{text.slice(4, n)}</span>
          <span style={{ opacity: Math.floor(f / 8) % 2 ? 0 : 0.8, fontWeight: 200 }}>|</span>
        </div>
      </Notch>
      {sub && <div style={{ position: "absolute", top: 560, fontFamily: FONT, fontSize: 46, color: INK, fontWeight: 300, opacity: interpolate(f, [60, 80], [0, 1], { ...c, easing: OUT }), translate: interpolate(f, [60, 84], ["0px 20px", "0px 0px"], { ...c, easing: OUT }) }}>{sub}</div>}
    </AbsoluteFill>
  );
};

// silver laptop turning toward camera, lock screen then desktop
const Laptop: React.FC = () => {
  const f = useCurrentFrame();
  const W = 1180, H = (W * 9) / 16;
  return (
    <AbsoluteFill style={{ background: `radial-gradient(ellipse at 50% 45%, #FFFFFF 0%, ${BG} 70%)`, perspective: 2800, justifyContent: "center", alignItems: "center" }}>
      <div style={{
        transformStyle: "preserve-3d", position: "relative", width: W + 36, height: H + 36, marginTop: 120,
        transform: `rotateX(${interpolate(f, [0, 120], [14, 4], { ...c, easing: OUT })}deg) rotateY(${interpolate(f, [0, 120], [-24, -6], { ...c, easing: OUT })}deg)`,
        scale: interpolate(f, [0, 120], [0.86, 0.98], { ...c, easing: OUT }),
      }}>
        <div style={{ position: "absolute", inset: 0, borderRadius: 26, background: "#0c0c0e", padding: 18, boxSizing: "border-box", boxShadow: "0 0 0 3px #c9cbd0, 0 60px 120px rgba(0,0,0,0.25)" }}>
          <div style={{ position: "relative", width: W, height: H, borderRadius: 8, overflow: "hidden" }}>
            <Video src={staticFile("lock.mp4")} muted style={{ position: "absolute", width: "100%", height: "100%" }} />
            <Sequence from={60} layout="absolute-fill">
              <AbsoluteFill style={{ opacity: interpolate(f, [60, 74], [0, 1], c) }}><Video src={staticFile("desk.mp4")} muted style={{ width: "100%", height: "100%" }} /></AbsoluteFill>
            </Sequence>
          </div>
        </div>
        <div style={{ position: "absolute", left: -110, right: -110, top: H + 36, height: 30, borderRadius: "0 0 26px 26px", background: "linear-gradient(#e4e5e8, #a9abb1)", transformOrigin: "50% 0%", rotate: "x -72deg" }} />
      </div>
      <Caption a="Your PC," b="now with a notch." at={40} end={121} top={90} color={INK} />
    </AbsoluteFill>
  );
};

// a slab of screen: thin bezel on top, notch clip hanging from it, gentle turn
const Slab: React.FC<{ children: React.ReactNode; len: number; ry: [number, number]; w?: number }> = ({ children, len, ry, w = 1500 }) => {
  const f = useCurrentFrame();
  return (
    <div style={{
      width: w, borderRadius: 30, overflow: "hidden", background: "#F5F5F7", borderTop: "10px solid #0c0c0e",
      boxShadow: "0 40px 90px rgba(0,0,0,0.18), 0 0 0 1px rgba(0,0,0,0.06)",
      transform: `rotateY(${interpolate(f, [0, len], ry, { ...c, easing: IN_OUT })}deg) rotateX(6deg)`,
      translate: interpolate(f, [0, 16], ["0px 50px", "0px 0px"], { ...c, easing: OUT }),
      opacity: interpolate(f, [0, 10], [0, 1], c),
    }}>{children}</div>
  );
};
const CloseUp: React.FC<{ len: number; a: string; b: string; ry: [number, number]; children: React.ReactNode }> = ({ len, a, b, ry, children }) => (
  <AbsoluteFill style={{ background: BG, perspective: 2400, justifyContent: "center", alignItems: "center" }}>
    <div style={{ marginTop: 140 }}><Slab len={len} ry={ry}>{children}</Slab></div>
    <Caption a={a} b={b} at={6} end={len} top={200} color={INK} />
  </AbsoluteFill>
);

// four flashes back to back (each clip 2.4 s played in 2 s)
const Power: React.FC = () => (
  <CloseUp len={240} a="Fn + Q." b="Every power mode." ry={[-10, 6]}>
    <Series>{["pw1_a.mp4", "pw2_a.mp4", "pw3_a.mp4", "pw4_a.mp4"].map((s) => (
      <Series.Sequence key={s} durationInFrames={60} layout="none"><NotchClip src={s} w={1500} rate={1.22} /></Series.Sequence>
    ))}</Series>
  </CloseUp>
);

const Montage: React.FC = () => {
  const f = useCurrentFrame();
  return (
    <AbsoluteFill style={{ background: BG, perspective: 2200, justifyContent: "center", alignItems: "center" }}>
      <div style={{ display: "grid", gridTemplateColumns: "800px 800px", gap: 40, marginTop: 150, transform: `rotateX(${interpolate(f, [0, 120], [20, 12], c)}deg)`, translate: interpolate(f, [0, 120], ["0px 30px", "0px -20px"], c) }}>
        {["silent_a.mp4", "charge_a.mp4", "wifi_a.mp4", "caps_a.mp4"].map((t, i) => (
          <div key={t} style={{
            borderRadius: 22, overflow: "hidden", borderTop: "7px solid #0c0c0e", boxShadow: "0 24px 60px rgba(0,0,0,0.15)",
            opacity: interpolate(f, [i * 5, i * 5 + 12], [0, 1], c), translate: interpolate(f, [i * 5, i * 5 + 20], ["0px 40px", "0px 0px"], { ...c, easing: OUT }),
          }}><NotchClip src={t} w={800} rate={1.5} /></div>
        ))}
      </div>
      <Caption a="And" b="everything else." at={6} end={120} top={140} color={INK} />
    </AbsoluteFill>
  );
};

export const PROMO_A_FRAMES = 1080;
export const PromoA: React.FC = () => (
  <AbsoluteFill style={{ background: BG }}>
    <Series>
      <Series.Sequence durationInFrames={90} name="Notch opens"><NotchOpen text="FakeLock" /></Series.Sequence>
      <Series.Sequence durationInFrames={120} name="Laptop"><Laptop /></Series.Sequence>
      <Series.Sequence durationInFrames={240} name="Power modes"><Power /></Series.Sequence>
      <Series.Sequence durationInFrames={120} name="Music"><CloseUp len={120} a="Your music," b="one hover away." ry={[10, -4]}><NotchClip src="player_a.mp4" w={1500} rate={2} /></CloseUp></Series.Sequence>
      <Series.Sequence durationInFrames={150} name="Quick Share"><CloseUp len={150} a="Quick Share," b="with live progress." ry={[-8, 4]}><NotchClip src="qs_a.mp4" w={1500} rate={2.4} /></CloseUp></Series.Sequence>
      <Series.Sequence durationInFrames={120} name="Privacy"><CloseUp len={120} a="Mic or camera on?" b="You'll know." ry={[8, -4]}><NotchClip src="rec_a.mp4" w={1500} rate={3.5} /></CloseUp></Series.Sequence>
      <Series.Sequence durationInFrames={120} name="Montage"><Montage /></Series.Sequence>
      <Series.Sequence durationInFrames={120} name="End card"><NotchOpen text="FakeLock" sub="Your PC, now with a notch." /></Series.Sequence>
    </Series>
    <Audio src={staticFile("music_a.wav")} />
  </AbsoluteFill>
);
