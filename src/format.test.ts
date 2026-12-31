import { describe, it, expect } from "vitest";
import { fmtBytes, fmtSpeed, fmtEta, pct } from "./format";

describe("fmtBytes", () => {
  it("formats bytes", () => {
    expect(fmtBytes(0)).toBe("0 B");
    expect(fmtBytes(500)).toBe("500 B");
    expect(fmtBytes(1024)).toBe("1.0 KB");
    expect(fmtBytes(1536)).toBe("1.5 KB");
    expect(fmtBytes(1_048_576)).toBe("1.0 MB");
    expect(fmtBytes(1_073_741_824)).toBe("1.0 GB");
  });
});

describe("fmtSpeed", () => {
  it("formats bytes per second", () => {
    expect(fmtSpeed(0)).toBe("0 B/s");
    expect(fmtSpeed(1024)).toBe("1.0 KB/s");
  });
});

describe("fmtEta", () => {
  it("formats seconds remaining", () => {
    expect(fmtEta(null)).toBe("…");
    expect(fmtEta(30)).toBe("30s left");
    expect(fmtEta(90)).toBe("1m 30s left");
    expect(fmtEta(3661)).toBe("1h 1m left");
  });
});

describe("pct", () => {
  it("computes percentage", () => {
    expect(pct(0, 100)).toBe(0);
    expect(pct(50, 100)).toBe(50);
    expect(pct(100, 100)).toBe(100);
    expect(pct(150, 100)).toBe(100);
    expect(pct(10, 0)).toBe(0);
  });
});
