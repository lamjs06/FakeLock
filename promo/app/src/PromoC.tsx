import React from "react";
import { AbsoluteFill, interpolate, Series, staticFile, useCurrentFrame } from "remotion";
import { Audio } from "@remotion/media";
import { c, FONT, Notch, NotchClip, OUT, useLayout } from "./common";

// Promo C "Colour fields": one flat colour per moment, the notch hangs from the top edge of the frame,
// one big word slams in. 900 frames = 30 s = 15 bars at 120 BPM.
export const Field: React.FC<{ bg: string; clip: string; rate: number; word: string; sub?: string; ink?: string }> = ({ bg, clip, rate, word, sub, ink = "white" }) => {
  const f = useCurrentFrame();
  return (
    <AbsoluteFill style={{ background: bg, alignItems: "center" }}>
      <div style={{ translate: interpolate(f, [0, 10], ["0px -60px", "0px 0px"], { ...c, easing: OUT }) }}><NotchClip src={clip} w={1920} rate={rate} /></div>
      <div style={{
        position: "absolute", top: 560, fontFamily: FONT, fontSize: 210, fontWeight: 600, letterSpacing: -8, color: ink,
        scale: interpolate(f, [2, 14], [1.25, 1], { ...c, easing: OUT }), opacity: interpolate(f, [2, 8], [0, 1], c),
      }}>{word}</div>
      {sub && <div style={{ position: "absolute", top: 830, fontFamily: FONT, fontSize: 44, fontWeight: 300, color: ink, opacity: interpolate(f, [12, 24], [0, 0.85], c) }}>{sub}</div>}
    </AbsoluteFill>
  );
};

export const Hello: React.FC<{ end?: boolean }> = ({ end }) => {
  const f = useCurrentFrame(); const L = useLayout();
  return (
    <AbsoluteFill style={{ background: "white", alignItems: "center" }}>
      <Notch w={interpolate(f, [0, 16], [220, 520], { ...c, easing: OUT })} h={interpolate(f, [0, 14], [0, 140], { ...c, easing: OUT })} />
      <div style={{ position: "absolute", top: L.top(470), fontFamily: FONT, fontSize: L.fs(end ? 170 : 130), letterSpacing: -5, color: "#111", opacity: interpolate(f, [12, 24], [0, 1], c), scale: interpolate(f, [12, 26], [1.15, 1], { ...c, easing: OUT }) }}>
        {end ? <><span style={{ fontWeight: 300 }}>Fake</span><span style={{ fontWeight: 600 }}>Lock</span></> : <><span style={{ fontWeight: 300 }}>Meet the </span><span style={{ fontWeight: 600 }}>notch.</span></>}
      </div>
      {end && <div style={{ position: "absolute", top: 700, fontFamily: FONT, fontSize: 46, fontWeight: 300, color: "#555", opacity: interpolate(f, [30, 44], [0, 1], c) }}>Your PC, now with a notch.</div>}
    </AbsoluteFill>
  );
};

export const PROMO_C_FRAMES = 900;
export const PromoC: React.FC = () => (
  <AbsoluteFill style={{ background: "white" }}>
    <Series>
      <Series.Sequence durationInFrames={60} name="Meet"><Hello /></Series.Sequence>
      <Series.Sequence durationInFrames={60} name="Quiet"><Field bg="#2F6BFF" clip="pw1_c.mp4" rate={1.22} word="Quiet." sub="Fn + Q" /></Series.Sequence>
      <Series.Sequence durationInFrames={60} name="Balance"><Field bg="#EDEDED" clip="pw2_c.mp4" rate={1.2} word="Balance." ink="#111" /></Series.Sequence>
      <Series.Sequence durationInFrames={60} name="Performance"><Field bg="#E8352B" clip="pw3_c.mp4" rate={1.25} word="Performance." /></Series.Sequence>
      <Series.Sequence durationInFrames={60} name="Custom"><Field bg="#8E44FF" clip="pw4_c.mp4" rate={1.25} word="Custom." /></Series.Sequence>
      <Series.Sequence durationInFrames={120} name="Music"><Field bg="#FF2D6F" clip="player_c.mp4" rate={2} word="Play." sub="Your music, one hover away." /></Series.Sequence>
      <Series.Sequence durationInFrames={120} name="Quick Share"><Field bg="#00B39B" clip="qs_c.mp4" rate={3} word="Share." sub="Quick Share, with live progress." /></Series.Sequence>
      <Series.Sequence durationInFrames={120} name="Privacy"><Field bg="#FFB020" clip="rec_c.mp4" rate={3.5} word="Rec." sub="Mic or camera on? You'll know." ink="#111" /></Series.Sequence>
      <Series.Sequence durationInFrames={30} name="Silent"><Field bg="#1C1C1E" clip="silent_c.mp4" rate={3} word="Silent." /></Series.Sequence>
      <Series.Sequence durationInFrames={30} name="Charging"><Field bg="#30D158" clip="charge_c.mp4" rate={2} word="Charging." ink="#111" /></Series.Sequence>
      <Series.Sequence durationInFrames={30} name="Wi-Fi"><Field bg="#0A84FF" clip="wifi_c.mp4" rate={4} word="Online." /></Series.Sequence>
      <Series.Sequence durationInFrames={30} name="Caps"><Field bg="#F2F2F2" clip="caps_c.mp4" rate={2} word="CAPS." ink="#111" /></Series.Sequence>
      <Series.Sequence durationInFrames={120} name="End card"><Hello end /></Series.Sequence>
    </Series>
    <Audio src={staticFile("music_c.wav")} />
  </AbsoluteFill>
);
