
let worker = null;
let audioCtx = null;
let activeSources = [];
let activeUtteranceId = -1;
let nextAudioStartTime = 0;
let oracleState = "DORMANT";
let ttsPct = 0;
let ttsLabel = "KOKORO-82M // STANDBY";
let llmPct = 0;
let llmLabel = "GEMMA3-270M // STANDBY";
let progressSeq = 0;
let subtitleText = "";
let subtitleSeq = 0;

function stopSpeechAndAudio() {
  for (const s of activeSources) {
    try { s.stop(); } catch {}
  }
  activeSources = [];
  nextAudioStartTime = 0;
}

async function playPcmChunk(utteranceId, samples, sampleRate) {
  if (!samples || !samples.length) return;
  try {
    if (!audioCtx) {
      const Ctx = window.AudioContext || window.webkitAudioContext;
      if (!Ctx) return;
      audioCtx = new Ctx();
    }
    if (audioCtx.state === "suspended") {
      await audioCtx.resume();
    }

    // If a new utterance started, cancel previous scheduled chunks cleanly
    if (utteranceId !== activeUtteranceId) {
      stopSpeechAndAudio();
      activeUtteranceId = utteranceId;
    }

    let peak = 0;
    for (let i = 0; i < samples.length; i += 16) {
      const v = Math.abs(samples[i]);
      if (v > peak) peak = v;
    }
    if (!isFinite(peak) || peak < 1e-4) return;

    const buf = audioCtx.createBuffer(1, samples.length, sampleRate || 24000);
    buf.getChannelData(0).set(samples);

    const src = audioCtx.createBufferSource();
    src.buffer = buf;

    // Subtle archival broadcast chain: gentle highpass + warm presence + faint hall echo
    const hp = audioCtx.createBiquadFilter();
    hp.type = "highpass";
    hp.frequency.value = 110;

    const dry = audioCtx.createGain();
    dry.gain.value = 0.95;

    const delay = audioCtx.createDelay(0.5);
    delay.delayTime.value = 0.085;
    const fb = audioCtx.createGain();
    fb.gain.value = 0.16;
    const lp = audioCtx.createBiquadFilter();
    lp.type = "lowpass";
    lp.frequency.value = 2400;
    const wet = audioCtx.createGain();
    wet.gain.value = 0.14;

    src.connect(hp);
    hp.connect(dry);
    dry.connect(audioCtx.destination);

    hp.connect(delay);
    delay.connect(lp);
    lp.connect(wet);
    wet.connect(audioCtx.destination);
    lp.connect(fb);
    fb.connect(delay);

    // Gapless scheduling across streamed clauses
    const now = audioCtx.currentTime;
    const startAt = Math.max(now + 0.02, nextAudioStartTime);
    nextAudioStartTime = startAt + buf.duration;

    activeSources.push(src);
    src.onended = () => {
      activeSources = activeSources.filter((s) => s !== src);
    };
    src.start(startAt);
  } catch (err) {
    console.warn("[oracle] playPcmChunk error:", err);
  }
}

export function oracle_set_enabled(enabled) {
  if (!enabled) {
    stopSpeechAndAudio();
    if (worker) {
      try { worker.terminate(); } catch {}
      worker = null;
    }
    oracleState = "DORMANT";
    ttsPct = 0;
    ttsLabel = "KOKORO-82M // STANDBY";
    llmPct = 0;
    llmLabel = "QWEN3.5-0.8B // STANDBY";
    progressSeq++;
    subtitleText = "";
    subtitleSeq++;
    return;
  }

  try {
    const Ctx = window.AudioContext || window.webkitAudioContext;
    if (Ctx) {
      if (!audioCtx) audioCtx = new Ctx();
      if (audioCtx.state === "suspended") audioCtx.resume().catch(() => {});
      // Play 1-sample silent buffer inside user gesture to guarantee AudioContext unlock
      const unlock = audioCtx.createBuffer(1, 1, 22050);
      const uSrc = audioCtx.createBufferSource();
      uSrc.buffer = unlock;
      uSrc.connect(audioCtx.destination);
      uSrc.start(0);
    }
  } catch {}

  if (!worker) {
    oracleState = "SUMMONING";
    ttsPct = 1;
    ttsLabel = "KOKORO-82M // BOOTING";
    llmPct = 0;
    llmLabel = "QWEN3.5-0.8B // QUEUED";
    progressSeq++;
    try {
      worker = new Worker("./oracle-worker.js", { type: "module" });
      worker.onmessage = (ev) => {
        const msg = ev.data;
        if (!msg) return;
        if (msg.type === "progress") {
          oracleState = msg.state || "SUMMONING";
          ttsPct = msg.tts_pct || 0;
          ttsLabel = msg.tts_label || ttsLabel;
          llmPct = msg.llm_pct || 0;
          llmLabel = msg.llm_label || llmLabel;
          progressSeq++;
        } else if (msg.type === "subtitle") {
          subtitleText = msg.text || "";
          subtitleSeq++;
        } else if (msg.type === "audio_chunk") {
          playPcmChunk(msg.utterance_id ?? 0, msg.samples, msg.sample_rate);
        } else if (msg.type === "audio") {
          playPcmChunk(++activeUtteranceId, msg.samples, msg.sample_rate);
        }
      };
      worker.onerror = (err) => {
        console.warn("[oracle] worker error:", err);
        oracleState = "TEXT_ONLY";
        ttsLabel = "KOKORO-82M // ERROR";
        llmLabel = "CCRU ARCHIVE // READY";
        progressSeq++;
      };
      worker.postMessage({ type: "init" });
    } catch {
      oracleState = "TEXT_ONLY";
      progressSeq++;
    }
  }
}

export function oracle_narrate(prompt, fallbackText, mode) {
  if (!worker) {
    subtitleText = fallbackText;
    subtitleSeq++;
    return;
  }
  worker.postMessage({
    type: "narrate",
    prompt,
    fallback_text: fallbackText,
    mode,
  });
}

export function oracle_state() { return oracleState; }
export function oracle_tts_pct() { return ttsPct >>> 0; }
export function oracle_tts_label() { return ttsLabel; }
export function oracle_llm_pct() { return llmPct >>> 0; }
export function oracle_llm_label() { return llmLabel; }
export function oracle_progress_seq() { return progressSeq >>> 0; }
export function oracle_subtitle() { return subtitleText; }
export function oracle_subtitle_seq() { return subtitleSeq >>> 0; }
