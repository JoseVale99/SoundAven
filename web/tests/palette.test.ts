import test from 'node:test';
import assert from 'node:assert/strict';
import palettes from '../src/palettes.generated.ts';
import { defaultWaveformColor, contrast, luminance, mixColors, waveformColor, webPalette } from '../src/palette.ts';
test('all desktop palettes stay legible in both website modes', () => {
  for (const [index, palette] of palettes.entries()) for (const dark of [false, true]) {
    const theme = webPalette(palette,dark,index===0);
    assert.equal(luminance(theme.bg)<.24,dark,palette.name);
    assert.ok(contrast(theme.text,theme.bg)>=4.5,palette.name);
    assert.ok(contrast(theme.accent,theme.bg)>=4.5,palette.name);
    for (const amp of [-1,0,.5,1,2,NaN]) {
      const wave=waveformColor(theme,amp);
      assert.match(wave,/^#[a-f0-9]{6}$/);
      assert.ok(contrast(wave,theme.bg)>=3.2,palette.name);
    }
  }
});
test('canvas color mixing clamps negative, overlaid and invalid amplitudes', () => {
  assert.equal(mixColors('#000000','#ffffff',-1),'#000000');
  assert.equal(mixColors('#000000','#ffffff',2),'#ffffff');
  assert.equal(mixColors('#000000','#ffffff',NaN),'#000000');
});

test('default theme retains the original warm gradient safely', () => {
  assert.equal(defaultWaveformColor(0,0),'hsl(12 96% 75%)');
  assert.equal(defaultWaveformColor(2,Math.PI/2),'hsl(24 96% 54%)');
  assert.equal(defaultWaveformColor(NaN,NaN),'hsl(12 96% 75%)');
});

test('light mode waveform is brighter than the text accent without losing contrast', () => {
  for (const palette of palettes.slice(1)) {
    const theme=webPalette(palette,false);
    const wave=waveformColor(theme,.5);
    assert.ok(luminance(wave)>=luminance(theme.accent),palette.name);
    assert.ok(contrast(wave,theme.bg)>=3.2,palette.name);
  }
});
