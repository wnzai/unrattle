import assert from 'node:assert/strict';

export async function contrast(page, selectors) {
  const values = await page.evaluate((selectors) => {
    const canvas = document.createElement('canvas');
    const ctx = canvas.getContext('2d', { willReadFrequently: true });
    const rgba = (color) => {
      ctx.clearRect(0, 0, 1, 1);
      ctx.fillStyle = color;
      ctx.fillRect(0, 0, 1, 1);
      return Array.from(ctx.getImageData(0, 0, 1, 1).data);
    };
    const blend = (above, below) => below.map((v, i) => (v * (255 - above[3]) + above[i] * above[3]) / 255);
    const luminance = (rgb) => rgb.reduce((sum, value, i) => {
      const c = value / 255;
      return sum + [0.2126, 0.7152, 0.0722][i] * (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4);
    }, 0);
    return selectors.flatMap((selector) => [...document.querySelectorAll(selector)].filter(
      (el) => el.getClientRects().length && !el.disabled,
    ).map((el) => {
      const layers = [];
      for (let node = el; node; node = node.parentElement) {
        layers.unshift(rgba(getComputedStyle(node).backgroundColor));
      }
      const bg = layers.reduce((prev, layer) => blend(layer, prev), [255, 255, 255]);
      const fg = blend(rgba(getComputedStyle(el).color), bg);
      const levels = [luminance(bg), luminance(fg)].sort((a, b) => a - b);
      return [selector, (levels[1] + 0.05) / (levels[0] + 0.05)];
    }));
  }, selectors);
  assert.ok(values.length);
  for (const [selector, ratio] of values) {
    assert.ok(ratio >= 4.5, `${selector}: contrast ${ratio.toFixed(2)}`);
  }
}
