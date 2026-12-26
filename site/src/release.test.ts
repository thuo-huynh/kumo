import { describe, expect, it } from "vitest";
import { pointToRelease } from "./release";

describe("the download buttons", () => {
  it("go to the newest files, and stay as they are when one is missing", () => {
    document.body.innerHTML = `<a href="/releases" data-download="setup"></a><em data-size="setup"></em><a href="/releases" data-download="portable"></a><i data-version></i>`;
    pointToRelease(document, { tag_name: "v0.3.0", assets: [{ name: "Kumo_0.3.0_x64-setup.exe", size: 17611549, browser_download_url: "https://example.com/setup.exe" }] });
    const [setup, portable] = document.querySelectorAll("a");
    expect(setup.href).toBe("https://example.com/setup.exe");
    expect(portable).toHaveAttribute("href", "/releases");
    expect(document.querySelector("em")).toHaveTextContent(".exe, 18 MB");
    expect(document.querySelector("i")).toHaveTextContent("0.3.0");
  });
});
