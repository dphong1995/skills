import { describe, it } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';

const css = readFileSync(new URL('../../assets/page/theme.css', import.meta.url), 'utf8');
// The two token blocks: the first :root (light) and the :root inside the dark media query, which overrides it.
const tokens = (block) => Object.fromEntries([...block.matchAll(/(--[\w-]+):\s*([^;]+);/g)].map((m) => [m[1], m[2].trim()]));
const light = tokens(/:root\s*\{([^}]*)\}/.exec(css)[1]);
const dark = { ...light, ...tokens(/prefers-color-scheme:\s*dark\)\s*\{\s*:root\s*\{([^}]*)\}/.exec(css)[1]) };

// spec.md, "Luồng dữ liệu / Kiểu": [token, dark, light].
const SPEC = [
  ['--page', '#17181b', '#ffffff'], ['--color-base-100', '#17181b', '#ffffff'], ['--surf', '#1f2125', '#f7f8fa'],
  ['--color-base-200', '#2a2d32', '#eceff3'], ['--code', '#1c1e22', '#f7f8fa'], ['--color-base-300', '#383c43', '#dde1e6'],
  ['--color-base-content', '#d9dce1', '#2a2e35'], ['--strong', '#f2f4f7', '#0f1217'], ['--muted', '#a4a9b3', '#5b626d'],
  ['--color-primary', '#8ab4ff', '#1d5bcb'], ['--color-info', '#8ab4ff', '#1d5bcb'], ['--color-primary-content', '#0e1726', '#ffffff'],
  ['--tint', '#222e42', '#e6effd'], ['--color-success', '#86d6a2', '#1a6e41'], ['--color-error', '#f2a09a', '#a83232'],
  ['--kw', '#c8adf7', '#7437c4'], ['--str', '#a0d8a4', '#1a6e41'],
];

const luminance = (hex) => {
  assert.match(hex || '', /^#[0-9a-f]{6}$/i);
  const [r, g, b] = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255).map((c) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4));
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
};
// An rgb(r g b / a) tint painted over a solid colour, as #rrggbb.
const blend = (tint, under) => {
  const [r, g, b, a] = /rgb\(([\d.]+) ([\d.]+) ([\d.]+) \/ ([\d.]+)\)/.exec(tint).slice(1).map(Number);
  return '#' + [r, g, b].map((c, i) => Math.round(c * a + parseInt(under.slice(1 + i * 2, 3 + i * 2), 16) * (1 - a)).toString(16).padStart(2, '0')).join('');
};
const ratio = (a, b) => {
  const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (hi + 0.05) / (lo + 0.05);
};

describe('theme tokens', () => {
  it('has the spec value of every token in both modes', () => {
    for (const [name, d, l] of SPEC) {
      assert.equal(dark[name], d, name + ' dark');
      assert.equal(light[name], l, name + ' light');
    }
  });

  it('every text colour reaches 4.5:1 in both modes', () => {
    const TEXT = ['--color-base-content', '--strong', '--muted', '--color-primary', '--color-success', '--color-error', '--color-warning'];
    const GROUND = ['--page', '--surf', '--color-base-200', '--code', '--tint'];
    const pairs = [...TEXT.flatMap((f) => GROUND.map((g) => [f, g])), ['--color-primary-content', '--color-primary']];
    for (const [mode, tk] of [['light', light], ['dark', dark]]) {
      for (const [f, g] of pairs) {
        const r = ratio(tk[f], tk[g]);
        assert.ok(r >= 4.5, `${mode}: ${f} on ${g} is ${r.toFixed(2)}`);
      }
    }
  });

  it('code colours reach 4.5:1 on a code block and on its tinted lines in both modes', () => {
    for (const [mode, tk] of [['light', light], ['dark', dark]]) {
      const grounds = [['--code', tk['--code']], ['--add', blend(tk['--add'], tk['--code'])], ['--del', blend(tk['--del'], tk['--code'])]];
      for (const [name, ground] of grounds) {
        for (const f of name === '--code' ? ['--kw', '--str', '--color-primary'] : ['--kw', '--str']) {
          const r = ratio(tk[f], ground);
          assert.ok(r >= 4.5, `${mode}: ${f} on ${name} is ${r.toFixed(2)}`);
        }
      }
    }
  });
});
