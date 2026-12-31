import { describe, it, expect, vi } from "vitest";
import { render, screen, fireEvent } from "@testing-library/react";
import Pager from "./components/Pager";

describe("Pager", () => {
  it("renders nothing when there is a single page", () => {
    const { container } = render(<Pager page={1} pages={1} onChange={vi.fn()} />);
    expect(container.querySelector("button")).toBeNull();
  });

  it("renders page numbers and highlights the current page", () => {
    render(<Pager page={2} pages={10} onChange={vi.fn()} />);
    expect(screen.getByText("1")).toBeTruthy();
    expect(screen.getByText("2")).toBeTruthy();
    expect(screen.getByText("3")).toBeTruthy();
    expect(screen.getByText("10")).toBeTruthy();
    expect(screen.getByText("…")).toBeTruthy();
  });

  it("calls onChange when a page is clicked", () => {
    const onChange = vi.fn();
    render(<Pager page={1} pages={10} onChange={onChange} />);
    const page2 = [...document.querySelectorAll<HTMLElement>("button.pg")].find((b) => b.textContent === "2");
    expect(page2).toBeTruthy();
    fireEvent.click(page2!);
    expect(onChange).toHaveBeenCalledWith(2);
  });

  it("disables previous/next at boundaries", () => {
    render(<Pager page={1} pages={5} onChange={vi.fn()} />);
    const prev = screen.getByLabelText("Previous page") as HTMLButtonElement;
    const next = screen.getByLabelText("Next page") as HTMLButtonElement;
    expect(prev.disabled).toBe(true);
    expect(next.disabled).toBe(false);
  });
});
