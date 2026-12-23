import { describe, expect, it } from "vitest";
import { follow } from "./videoSync";

describe("follow", () => {
  it("leaves a picture that is close alone, at the speed of the sound", () => {
    expect(follow(0.03, 1.5)).toEqual({ seek: false, rate: 1.5 });
  });

  it("slows a picture that is ahead and speeds up one that is behind", () => {
    expect(follow(0.1)).toEqual({ seek: false, rate: 0.95 });
    expect(follow(-0.5)).toEqual({ seek: false, rate: 1.1 });
  });

  it("jumps when it is far off", () => {
    expect(follow(-3)).toEqual({ seek: true });
  });

  it("settles a sound clock that runs a little fast", () => {
    let sound = 0;
    let picture = -0.6;
    let rate = 1;
    for (let i = 0; i < 80; i++) {
      sound += 0.25 * 1.0005;
      picture += 0.25 * rate;
      const nudge = follow(picture - sound);
      if (!nudge.seek) rate = nudge.rate;
    }
    expect(Math.abs(picture - sound)).toBeLessThan(0.05);
  });
});
