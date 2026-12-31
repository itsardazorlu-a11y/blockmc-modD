import { describe, it, expect, beforeEach } from "vitest";
import { t, setLang } from "./i18n";

describe("t (translation)", () => {
  beforeEach(() => setLang("en"));

  it("returns English string by default", () => {
    expect(t("Library")).toBe("Library");
    expect(t("Play")).toBe("Play");
  });

  it("replaces {0} placeholders", () => {
    expect(t("{0} update(s) available.", 3)).toBe("3 update(s) available.");
  });

  it("switches to Turkish", () => {
    setLang("tr");
    expect(t("Library")).toBe("Kütüphane");
    expect(t("Play")).toBe("Oyna");
    setLang("en");
  });

  it("falls back to English when Turkish key is missing", () => {
    setLang("tr");
    expect(t("Some missing key")).toBe("Some missing key");
    setLang("en");
  });
});
