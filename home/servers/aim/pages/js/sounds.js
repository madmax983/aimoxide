// Sound effects, synthesised: there are no recordings. All are our own.

/** One swept oscillator with a quick attack and an exponential tail. */
function tone(ctx, out, { at = 0, type = 'sine', from, to = from, length, level = 0.5 }) {
  const start = ctx.currentTime + at;
  const osc = ctx.createOscillator();
  const gain = ctx.createGain();
  osc.type = type;
  osc.frequency.setValueAtTime(from, start);
  osc.frequency.exponentialRampToValueAtTime(to, start + length);
  gain.gain.setValueAtTime(0.0001, start);
  gain.gain.exponentialRampToValueAtTime(level, start + 0.012);
  gain.gain.exponentialRampToValueAtTime(0.0001, start + length);
  osc.connect(gain).connect(out);
  osc.start(start);
  osc.stop(start + length + 0.02);
}

/** Filtered noise: latches, wood, air. */
function noise(ctx, out, { at = 0, frequency, q = 1, length, level = 0.5 }) {
  const start = ctx.currentTime + at;
  const buffer = ctx.createBuffer(1, Math.ceil(ctx.sampleRate * length), ctx.sampleRate);
  const samples = buffer.getChannelData(0);
  for (let i = 0; i < samples.length; i += 1) samples[i] = (Math.random() * 2 - 1) * (1 - i / samples.length) ** 2;
  const source = ctx.createBufferSource();
  source.buffer = buffer;
  const filter = ctx.createBiquadFilter();
  filter.type = 'bandpass';
  filter.frequency.value = frequency;
  filter.Q.value = q;
  const gain = ctx.createGain();
  gain.gain.value = level;
  source.connect(filter).connect(gain).connect(out);
  source.start(start);
}

const EFFECTS = {
  // Latch, then a hinge that creaks upwards in little sticks and slips.
  doorOpen(ctx, out) {
    noise(ctx, out, { frequency: 2400, q: 3, length: 0.04, level: 0.9 });
    for (let i = 0; i < 7; i += 1) {
      const pitch = 210 + i * 34 + (i % 2) * 26;
      tone(ctx, out, { at: 0.07 + i * 0.045, type: 'sawtooth', from: pitch, to: pitch * 1.12, length: 0.05, level: 0.13 });
    }
    tone(ctx, out, { at: 0.42, type: 'triangle', from: 660, to: 880, length: 0.16, level: 0.22 });
  },
  // A short falling creak, a thud and the latch.
  doorClose(ctx, out) {
    for (let i = 0; i < 3; i += 1) {
      tone(ctx, out, { at: i * 0.04, type: 'sawtooth', from: 330 - i * 50, to: 280 - i * 50, length: 0.045, level: 0.1 });
    }
    tone(ctx, out, { at: 0.14, from: 150, to: 48, length: 0.2, level: 0.9 });
    noise(ctx, out, { at: 0.14, frequency: 420, q: 0.8, length: 0.12, level: 0.9 });
    noise(ctx, out, { at: 0.27, frequency: 2600, q: 4, length: 0.03, level: 0.6 });
  },
  // Three bubbles coming up.
  receive(ctx, out) {
    tone(ctx, out, { from: 520, to: 780, length: 0.1, level: 0.4 });
    tone(ctx, out, { at: 0.08, from: 700, to: 1050, length: 0.1, level: 0.4 });
    tone(ctx, out, { at: 0.17, from: 930, to: 1390, length: 0.16, level: 0.35 });
  },
  // One bubble going down.
  send(ctx, out) {
    tone(ctx, out, { from: 880, to: 440, length: 0.09, level: 0.28 });
    noise(ctx, out, { frequency: 3200, q: 1, length: 0.05, level: 0.12 });
  },
  // Two claws on a tin can.
  warned(ctx, out) {
    for (const at of [0, 0.17]) {
      tone(ctx, out, { at, type: 'square', from: 196, to: 165, length: 0.14, level: 0.2 });
      tone(ctx, out, { at, type: 'square', from: 277, to: 233, length: 0.14, level: 0.12 });
    }
  },
};

const VOLUME = 0.22;

/** `enabled()` is asked at each sound. Silent until `unlock()`, called from a user gesture. */
export function createSounds({ enabled, AudioContext = globalThis.AudioContext }) {
  let ctx = null;
  let out = null;
  return {
    unlock() {
      if (!AudioContext) return;
      if (!ctx) {
        ctx = new AudioContext();
        out = ctx.createGain();
        out.gain.value = VOLUME;
        out.connect(ctx.destination);
      }
      if (ctx.state === 'suspended') ctx.resume().catch(() => {});
    },
    play(name) {
      // While suspended, sounds would pile up and all play at once later.
      if (!enabled() || ctx?.state !== 'running') return;
      EFFECTS[name]?.(ctx, out);
    },
  };
}
