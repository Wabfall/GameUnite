/** The part of a picture that is not transparent, as a CSS `inset()` in percent, or null when it is
 * all of it (or nothing at all). `rgba` holds `w` × `h` pixels. */
export function opaqueInset(rgba: Uint8ClampedArray, w: number, h: number): string | null {
  let [top, right, bottom, left] = [h, -1, -1, w];
  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) {
      if (rgba[(y * w + x) * 4 + 3] < 24) continue;
      if (y < top) top = y;
      if (y > bottom) bottom = y;
      if (x < left) left = x;
      if (x > right) right = x;
    }
  }
  if (right < 0) return null;
  const pc = (n: number, of: number) => `${Math.round((n / of) * 1000) / 10}%`;
  const sides = [pc(top, h), pc(w - 1 - right, w), pc(h - 1 - bottom, h), pc(left, w)];
  return sides.every((s) => s === "0%") ? null : `inset(${sides.join(" ")})`;
}

/** `opaqueInset` of a logo by its URL. Many come with an empty border, which shrinks them and moves
 * them away from the text under them. Null too when the picture cannot be read. */
export function logoInset(url: string): Promise<string | null> {
  return new Promise((done) => {
    const img = new Image();
    img.crossOrigin = "anonymous";
    img.onerror = () => done(null);
    img.onload = () => {
      try {
        const c = document.createElement("canvas");
        c.width = Math.min(200, img.naturalWidth);
        c.height = Math.max(1, Math.round((c.width * img.naturalHeight) / img.naturalWidth));
        const ctx = c.getContext("2d", { willReadFrequently: true })!;
        ctx.drawImage(img, 0, 0, c.width, c.height);
        done(opaqueInset(ctx.getImageData(0, 0, c.width, c.height).data, c.width, c.height));
      } catch {
        done(null);
      }
    };
    img.src = url;
  });
}
