import { Composition } from "remotion";
import { PromoA, PROMO_A_FRAMES } from "./PromoA";
import { PromoC, PROMO_C_FRAMES } from "./PromoC";
import { PromoC2, PROMO_C2_FRAMES } from "./PromoC2";
import { PromoC3, PROMO_C3_FRAMES } from "./PromoC3";
import { PromoD, PROMO_D_FRAMES } from "./PromoD";

export const RemotionRoot: React.FC = () => (
  <>
    <Composition id="PromoD" component={PromoD} durationInFrames={PROMO_D_FRAMES} fps={30} width={1920} height={1080} />
    <Composition id="PromoDPortrait" component={PromoD} durationInFrames={PROMO_D_FRAMES} fps={30} width={1080} height={1920} />
    <Composition id="PromoC3" component={PromoC3} durationInFrames={PROMO_C3_FRAMES} fps={30} width={1920} height={1080} />
    <Composition id="PromoC3Portrait" component={PromoC3} durationInFrames={PROMO_C3_FRAMES} fps={30} width={1080} height={1920} />
    <Composition id="PromoC2" component={PromoC2} durationInFrames={PROMO_C2_FRAMES} fps={30} width={1920} height={1080} />
    <Composition id="PromoA" component={PromoA} durationInFrames={PROMO_A_FRAMES} fps={30} width={1920} height={1080} />
    <Composition id="PromoC" component={PromoC} durationInFrames={PROMO_C_FRAMES} fps={30} width={1920} height={1080} />
  </>
);
