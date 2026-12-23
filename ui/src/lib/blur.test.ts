import { describe, expect, it } from "vitest";

const sources = import.meta.glob(["../**/*.css", "../**/*.svelte"], { query: "?raw", import: "default", eager: true });

describe("background blur", () => {
  // The minifier drops `backdrop-filter` when its `-webkit-` name is written after it: the bars
  // and dialogs then lose their blur on Android and Windows, only in the built app.
  it("writes the -webkit- name first", () => {
    const wrong = Object.entries(sources)
      .filter(([, css]) => /^\s*backdrop-filter:[^;]*;\s*-webkit-backdrop-filter:/m.test(css as string))
      .map(([file]) => file);
    expect(Object.keys(sources).length).toBeGreaterThan(20);
    expect(wrong).toEqual([]);
  });
});
