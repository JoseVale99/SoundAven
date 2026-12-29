export type Palette = { bg: string; text: string; accent: string };
type RGB = [number, number, number];
function rgb(hex: string): RGB {
  if (!/^#[0-9a-f]{6}$/i.test(hex)) throw new Error('Invalid palette color');
  return [1, 3, 5].map(i => parseInt(hex.slice(i, i + 2), 16)) as RGB;
}
export function mixColors(a: string, b: string, weight: number): string {
  const first = rgb(a), second = rgb(b);
  const w = Number.isFinite(weight) ? Math.min(1, Math.max(0, weight)) : 0;
  return '#' + first.map((part, i) => Math.round(part * (1 - w) + second[i] * w).toString(16).padStart(2, '0')).join('');
}
export function luminance(hex: string): number {
  const [r, g, b] = rgb(hex).map(v => {
    const x = v / 255;
    return x <= .04045 ? x / 12.92 : ((x + .055) / 1.055) ** 2.4;
  });
  return .2126 * r + .7152 * g + .0722 * b;
}
export function contrast(a: string, b: string): number {
  const x = luminance(a), y = luminance(b);
  return (Math.max(x,y) + .05) / (Math.min(x,y) + .05);
}
function readable(color: string, bg: string, min = 4.5): string {
  if (contrast(color, bg) >= min) return color;
  const target = contrast('#ffffff',bg) >= contrast('#000000',bg) ? '#ffffff' : '#000000';
  for (let i=1;i<=100;i++) {
    const candidate = mixColors(color,target,i/100);
    if (contrast(candidate,bg) >= min) return candidate;
  }
  return target;
}
export function webPalette(palette: Palette, dark: boolean, isDefault = false): Palette {
  if (!dark && isDefault) {
    return { bg:'#faf9f5', text:'#1b1a18', accent:readable('#ef5021','#faf9f5') };
  }
  const nativeDark = luminance(palette.bg) < .24;
  const bg = nativeDark === dark ? palette.bg : dark
    ? mixColors('#101113',palette.text,.28)
    : mixColors('#faf9f5',palette.bg,.065);
  const text = readable(nativeDark === dark ? palette.text : dark ? '#faf9f5' : '#1b1a18',bg,7);
  const accent = readable(palette.accent,bg);
  return {bg,text,accent};
}
export function waveformColor(palette: Palette, amplitude: number): string {
  // Numeric sRGB instead of Canvas color-mix(); clamp overlapping envelopes.
  const a = Number.isFinite(amplitude) ? Math.min(1,Math.max(0,amplitude)) : 0;
  // Keep the waves vivid rather than blending them toward dark text.
  // On light surfaces, clamp the brighter gradient to a safe visual contrast.
  return readable(mixColors(palette.accent,'#ffffff',.10+(1-a)*.18),palette.bg,3.2);
}

// Preserve SoundAven's original warm orange gradient for the default theme.
export function defaultWaveformColor(amplitude: number, phase: number): string {
  const a = Number.isFinite(amplitude) ? Math.min(1, Math.max(0, amplitude)) : 0;
  const hue = 12 + 12 * Math.sin(Number.isFinite(phase) ? phase : 0) ** 2;
  return `hsl(${hue} 96% ${75 - 21 * a}%)`;
}
