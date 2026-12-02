import React from "react";
import { Easing, interpolate, staticFile, useCurrentFrame, useVideoConfig } from "remotion";
import { Video } from "@remotion/media";

export const FONT = '"Segoe UI Variable Display", "Segoe UI", sans-serif';
export const OUT = Easing.bezier(0.16, 1, 0.3, 1);
export const IN_OUT = Easing.bezier(0.65, 0, 0.35, 1);
export const c = { extrapolateLeft: "clamp", extrapolateRight: "clamp" } as const;

// a notch: hangs from the top edge, concave shoulders (r) into the edge, rounded bottom corners (R)
export const notchPath = (w: number, h: number, r = 18, R = 34) => {
  const x0 = r, x1 = r + w;
  return `M0 0 A${r} ${r} 0 0 1 ${x0} ${r} V${h - R} A${R} ${R} 0 0 0 ${x0 + R} ${h} H${x1 - R} A${R} ${R} 0 0 0 ${x1} ${h - R} V${r} A${r} ${r} 0 0 1 ${x1 + r} 0 Z`;
};
export const Notch: React.FC<{ w: number; h: number; color?: string; children?: React.ReactNode; style?: React.CSSProperties }> = ({ w, h, color = "#000", children, style }) => (
  <div style={{ position: "relative", width: w + 36, height: Math.max(h, 1), ...style }}>
    <svg width={w + 36} height={Math.max(h, 1)} style={{ position: "absolute", inset: 0, overflow: "visible" }}>
      <path d={notchPath(w, Math.max(h, 40), 18, Math.min(34, h / 2))} fill={color} transform={`translate(0 ${Math.min(0, h - 40)})`} />
    </svg>
    <div style={{ position: "absolute", left: 18, width: w, top: 0, height: h, display: "flex", alignItems: "center", justifyContent: "center", overflow: "hidden" }}>{children}</div>
  </div>
);

// light + bold headline that rises in and fades out before the cut
export const Caption: React.FC<{ a: string; b: string; at: number; end: number; top?: number; size?: number; color?: string }> = ({ a, b, at, end, top = 150, size = 64, color = "white" }) => {
  const f = useCurrentFrame();
  return (
    <div style={{
      position: "absolute", top, width: "100%", textAlign: "center", fontFamily: FONT, fontSize: size, color, letterSpacing: -1,
      opacity: interpolate(f, [at, at + 18, end - 10, end], [0, 1, 1, 0], { ...c, easing: OUT }),
      translate: interpolate(f, [at, at + 24], ["0px 24px", "0px 0px"], { ...c, easing: OUT }),
    }}>
      <span style={{ fontWeight: 300 }}>{a} </span><span style={{ fontWeight: 600 }}>{b}</span>
    </div>
  );
};

// a notch clip (1440x320, notch hanging from its top edge) at width w, sped up to fit
export const NotchClip: React.FC<{ src: string; w: number; rate?: number }> = ({ src, w, rate = 1 }) => (
  <Video src={staticFile(src)} muted playbackRate={rate} style={{ display: "block", width: w, height: (w * 320) / 1440 }} />
);

// portrait (9:16) or landscape: texts move down and shrink a little in portrait, wide rows wrap
export const useLayout = () => {
  const { width, height } = useVideoConfig();
  const P = height > width;
  return { P, W: width, H: height, top: (t: number) => (P ? Math.round(t * 1.5 + 60) : t), fs: (s: number) => (P ? Math.round(s * 0.8) : s) };
};
