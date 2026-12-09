import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

const css = readFileSync("src/styles.css", "utf8");

describe("focus styles", () => {
  it("reserves the bold width so a focused tile does not shift its neighbours", () => {
    expect(css).toMatch(/\[data-nav-id\]\[data-label\]::after\s*{[^}]*attr\(data-label\)[^}]*font-weight: 700/);
  });

  it("leaves room for the ring, its offset and the scale between tiles", () => {
    for (const selector of [".videos__list", ".a11y__menu"]) {
      const block = css.slice(css.indexOf(`${selector} {`));
      const gap = /gap: (\d+)px/.exec(block.slice(0, block.indexOf("}")));
      expect(Number(gap?.[1])).toBeGreaterThanOrEqual(16);
    }
  });
});
