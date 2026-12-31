import { describe, it, expect } from "vitest";
import { render, screen } from "@testing-library/react";
import HitCard from "./components/HitCard";

const hit = {
  project_id: "abc123",
  title: "Sodium",
  description: "A mod that improves FPS",
  icon_url: null,
  downloads: 1234567,
  follows: 89012,
  author: "jellysquid3",
  categories: ["fabric", "optimization"],
};

describe("HitCard", () => {
  it("renders title, author, description and stats", () => {
    render(<HitCard hit={hit} action={null} />);
    expect(screen.getByText("Sodium")).toBeTruthy();
    expect(screen.getByText(/by jellysquid3/)).toBeTruthy();
    expect(screen.getByText("A mod that improves FPS")).toBeTruthy();
    expect(screen.getByText(/⬇ 1.2M/)).toBeTruthy();
    expect(screen.getByText(/♥ 89k/)).toBeTruthy();
  });

  it("renders category tags", () => {
    render(<HitCard hit={hit} action={null} />);
    expect(screen.getByText("fabric")).toBeTruthy();
    expect(screen.getByText("optimization")).toBeTruthy();
  });

  it("shows a fallback icon when no icon_url", () => {
    render(<HitCard hit={hit} action={null} />);
    expect(screen.getByText("S")).toBeTruthy();
  });
});
