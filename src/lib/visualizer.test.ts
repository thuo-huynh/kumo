import { auroraColors } from "./aurora";
import { BANDS, follow, settled, silence } from "./visualizer";

const all = (level: number) => Array<number>(BANDS).fill(level);

describe("the levels a Visualizer shows", () => {
  it("rise faster than they fall, and come to rest", () => {
    const levels = silence();
    expect(settled(levels)).toBe(true);
    follow(levels, all(1), 0.05);
    const risen = levels.bands[0];
    expect(risen).toBeGreaterThan(0.6);
    follow(levels, [], 0.05);
    expect(risen - levels.bands[0]).toBeLessThan(risen / 4);
    // The peak stays above what fell.
    expect(levels.peaks[0]).toBeGreaterThan(levels.bands[0]);
    for (let i = 0; i < 300; i++) follow(levels, [], 0.033);
    expect(settled(levels)).toBe(true);
  });

  it("come out the same on a slow and a fast screen", () => {
    const [slow, fast] = [silence(), silence()];
    for (let i = 0; i < 30; i++) follow(slow, all(0.8), 1 / 60);
    for (let i = 0; i < 82; i++) follow(fast, all(0.8), 0.5 / 82);
    expect(slow.bass).toBeCloseTo(fast.bass, 2);
  });

  it("keep bass, middle and treble apart", () => {
    const levels = silence();
    follow(levels, all(0).fill(1, 0, 12), 1);
    expect(levels.bass).toBeGreaterThan(0.9);
    expect(levels.treble).toBe(0);
  });
});

describe("the colours of the aurora", () => {
  it("take the white out of a pale Accent, and leave white itself white", () => {
    const { low } = auroraColors("#7cd4ff", "#3d48b8");
    expect(low[2]).toBeCloseTo(1);
    expect(low[0]).toBeLessThan(0.3);
    const white = auroraColors("#ffffff", "#2e2e2e").low;
    expect(new Set(white.map((c) => c.toFixed(3))).size).toBe(1);
    expect(white[0]).toBeCloseTo(1);
  });
});
