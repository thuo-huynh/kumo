import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { Cover } from "./Cover";

describe("Cover", () => {
  it("loads through the disk cache and falls back to the placeholder", () => {
    render(<Cover url="https://lh3.googleusercontent.com/a" size={160} alt="Record" />);
    const img = screen.getByRole("img", { name: "Record" });
    expect(img.getAttribute("src")).toContain("kumo-cover://localhost/?url=https%3A%2F%2Flh3");
    expect(img.getAttribute("src")).toContain("size=226");
    expect(img).toHaveAttribute("loading", "lazy");
    fireEvent.error(img);
    expect(img.getAttribute("src")).not.toContain("kumo-cover");
  });

  it("uses the placeholder when there is no cover", () => {
    render(<Cover size={40} alt="None" kind="artist" />);
    expect(screen.getByRole("img", { name: "None" }).getAttribute("src")).not.toContain("kumo-cover");
  });
});
