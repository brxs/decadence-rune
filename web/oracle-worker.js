// Dedicated Module Web Worker for Decadence Rune Local Voice Oracle.
// Loaded lazily ONLY when the Host user clicks [SUMMON THE ORACLE] (or presses V).
//
// Resource-light architecture:
// 1. Defaults to LIGHT MODE (Kokoro-82M q8/q4 WASM + curated CCRU archive scripts):
//    - ~70-85% less memory than fp32 WebGPU + avoids GPU contention with the Relic 3D scene.
//    - Skips downloading/running the ~250-400 MB local LLM unless explicitly toggled ON.
// 2. Optional LOCAL LLM mode can be toggled on/off live from the collapsible Oracle config panel.
// 3. Clause-level streaming & throttled subtitle updates keep main-thread overhead minimal.

let transformers = null;
let kokoroTts = null;
let llmPipe = null;
let ttsReady = false;
let llmReady = false;
let llmEnabled = false;
let llmLoading = false;
let loadingStarted = false;
let busy = false;
let pendingNarrate = null;
let currentUtteranceId = 0;

let ttsPct = 0;
let llmPct = 0;
let ttsLabel = "KOKORO-82M // STANDBY";
let llmLabel = "CCRU ARCHIVE // LIGHT MODE";
let oracleState = "SUMMONING";

function postProgress() {
  self.postMessage({
    type: "progress",
    state: oracleState,
    tts_pct: ttsPct,
    tts_label: ttsLabel,
    llm_pct: llmPct,
    llm_label: llmLabel,
  });
}

function makeByteProgressTracker(onPct) {
  const files = new Map();
  return (info) => {
    if (!info || !info.file) return;
    if (typeof info.loaded === "number" && typeof info.total === "number" && info.total > 0) {
      files.set(info.file, { loaded: info.loaded, total: info.total });
      let sumLoaded = 0;
      let sumTotal = 0;
      for (const f of files.values()) {
        sumLoaded += f.loaded;
        sumTotal += f.total;
      }
      if (sumTotal > 0) {
        onPct(Math.min(95, Math.round((sumLoaded / sumTotal) * 95)));
      }
    } else if (typeof info.progress === "number" && files.size === 0) {
      onPct(Math.min(95, Math.round(info.progress * 0.95)));
    }
  };
}

function sanitizeChunk(s) {
  return String(s || "")
    .replace(/<think>[\s\S]*?<\/think>/gi, "")
    .replace(/<think>[\s\S]*/gi, "")
    .replace(/[*_`#>[\]]/g, "")
    .replace(/♠/g, " of Spades")
    .replace(/♥/g, " of Hearts")
    .replace(/♦/g, " of Diamonds")
    .replace(/♣/g, " of Clubs")
    .replace(/::/g, " to ")
    .replace(/\s+/g, " ")
    .trim();
}

async function loadKokoroTts() {
  const urls = [
    "https://cdn.jsdelivr.net/npm/kokoro-js@1.2.1/+esm",
    "https://esm.sh/kokoro-js@1.2.1",
  ];
  let KokoroTTS = null;
  for (const url of urls) {
    try {
      const mod = await import(url);
      if (mod && mod.KokoroTTS) {
        KokoroTTS = mod.KokoroTTS;
        break;
      }
    } catch (err) {
      console.warn("[oracle-worker] kokoro-js import failed:", url, err?.message || err);
    }
  }
  if (!KokoroTTS) return false;

  // Prefer quantized WASM (q8 ~92 MB, q4 ~45 MB) over fp32 WebGPU (~330 MB) so TTS
  // uses a fraction of the memory and never contends with Relic's 3D WebGPU render loop.
  const configs = [
    { dtype: "q8", device: "wasm", tag: "KOKORO-Q8" },
    { dtype: "q4", device: "wasm", tag: "KOKORO-Q4" },
    { dtype: "fp32", device: "webgpu", tag: "KOKORO-GPU" },
  ];
  for (const cfg of configs) {
    const tracker = makeByteProgressTracker((p) => {
      if (p > ttsPct) {
        ttsPct = p;
        ttsLabel = `${cfg.tag} // ${String(p).padStart(2, "0")}%`;
        postProgress();
      }
    });
    try {
      kokoroTts = await KokoroTTS.from_pretrained("onnx-community/Kokoro-82M-v1.0-ONNX", {
        dtype: cfg.dtype,
        device: cfg.device,
        progress_callback: tracker,
      });
      ttsPct = 97;
      ttsLabel = `${cfg.tag} // WARMING`;
      postProgress();
      try {
        await kokoroTts.generate("Ready.", { voice: "bm_george", speed: 1.0 });
      } catch (_) {}
      ttsReady = true;
      ttsPct = 100;
      ttsLabel = `${cfg.tag} // ONLINE`;
      return true;
    } catch (err) {
      console.warn("[oracle-worker] Kokoro load failed:", cfg, err?.message || err);
    }
  }
  return false;
}

async function importTransformers() {
  if (transformers) return transformers;
  const urls = [
    "https://cdn.jsdelivr.net/npm/@huggingface/transformers@latest/+esm",
    "https://cdn.jsdelivr.net/npm/@huggingface/transformers@3/+esm",
    "https://esm.sh/@huggingface/transformers@3",
  ];
  for (const url of urls) {
    try {
      const mod = await import(url);
      if (mod && mod.pipeline && mod.env) {
        mod.env.useBrowserCache = true;
        mod.env.allowLocalModels = false;
        transformers = mod;
        return mod;
      }
    } catch (err) {
      console.warn("[oracle-worker] transformers import failed:", url, err?.message || err);
    }
  }
  return null;
}

async function loadLocalLlm() {
  if (llmReady || llmLoading || !llmEnabled) return;
  llmLoading = true;
  llmPct = 1;
  llmLabel = "GEMMA3-270M // FETCHING";
  postProgress();

  try {
    const tf = await importTransformers();
    if (!tf || !llmEnabled) return;

    const llmCandidates = [
      { id: "onnx-community/gemma-3-270m-it-ONNX", tag: "GEMMA3-270M", opts: { dtype: "q4f16", device: "webgpu" } },
      { id: "onnx-community/gemma-3-270m-it-ONNX", tag: "GEMMA3-270M", opts: { dtype: "q4", device: "wasm" } },
      { id: "onnx-community/SmolLM2-360M-Instruct", tag: "SMOLLM2-360M", opts: { dtype: "q4", device: "wasm" } },
    ];
    for (const cand of llmCandidates) {
      if (!llmEnabled) return;
      llmPct = 1;
      llmLabel = `${cand.tag} // LOADING`;
      postProgress();
      const tracker = makeByteProgressTracker((p) => {
        if (p !== llmPct) {
          llmPct = p;
          llmLabel = `${cand.tag} // ${String(p).padStart(2, "0")}%`;
          postProgress();
        }
      });
      try {
        const pipe = await tf.pipeline("text-generation", cand.id, {
          ...cand.opts,
          progress_callback: tracker,
        });
        if (!llmEnabled) {
          try { await pipe.dispose?.(); } catch (_) {}
          return;
        }
        llmPct = 97;
        llmLabel = `${cand.tag} // WARMING`;
        postProgress();
        try {
          await pipe([{ role: "user", content: "Ok" }], {
            max_new_tokens: 1,
            do_sample: false,
          });
        } catch (_) {}
        llmPipe = pipe;
        llmReady = true;
        llmPct = 100;
        llmLabel = `${cand.tag} // ONLINE`;
        break;
      } catch (err) {
        console.warn("[oracle-worker] LLM load failed:", cand.id, cand.opts, err?.message || err);
      }
    }
  } finally {
    llmLoading = false;
    updateOracleState();
    postProgress();
  }
}

async function unloadLocalLlm() {
  llmEnabled = false;
  llmReady = false;
  if (llmPipe) {
    const old = llmPipe;
    llmPipe = null;
    try { await old.dispose?.(); } catch (_) {}
  }
  llmPct = 0;
  llmLabel = "CCRU ARCHIVE // LIGHT MODE";
  updateOracleState();
  postProgress();
}

function updateOracleState() {
  if (ttsReady && llmReady && llmEnabled) {
    oracleState = "LIVE";
  } else if (ttsReady) {
    oracleState = "NEURAL";
  } else if (loadingStarted) {
    oracleState = "TEXT_ONLY";
  }
}

async function initModels(useLlm) {
  llmEnabled = Boolean(useLlm);
  if (loadingStarted) {
    if (llmEnabled && !llmReady && !llmLoading) {
      await loadLocalLlm();
    }
    return;
  }
  loadingStarted = true;
  oracleState = "SUMMONING";
  ttsPct = 2;
  ttsLabel = "KOKORO-Q8 // FETCHING";
  llmPct = 0;
  llmLabel = llmEnabled ? "GEMMA3-270M // QUEUED" : "CCRU ARCHIVE // LIGHT MODE";
  postProgress();

  const okTts = await loadKokoroTts();
  if (okTts) {
    oracleState = "NEURAL";
    postProgress();
    if (pendingNarrate) {
      drainQueue();
    }
  } else {
    ttsPct = 100;
    ttsLabel = "KOKORO // UNAVAILABLE";
    oracleState = "TEXT_ONLY";
    postProgress();
  }

  if (llmEnabled) {
    await loadLocalLlm();
  } else {
    llmPct = 100;
    llmLabel = "CCRU ARCHIVE // LIGHT MODE";
    updateOracleState();
    postProgress();
  }
}

async function synthesizeAndPostChunk(text, mode, utteranceId) {
  if (!text || utteranceId !== currentUtteranceId || !ttsReady || !kokoroTts) return;
  try {
    const voice = mode === "Subdecadence" ? "af_nicole" : "bm_george";
    const speed = mode === "Subdecadence" ? 0.96 : 1.0;
    const audio = await kokoroTts.generate(text, { voice, speed });
    if (utteranceId !== currentUtteranceId) return;
    const raw = audio?.audio;
    const sampleRate = audio?.sampling_rate || 24000;
    if (raw && raw.length > 0) {
      const samples = new Float32Array(raw.length);
      samples.set(raw);
      self.postMessage(
        { type: "audio_chunk", utterance_id: utteranceId, samples, sample_rate: sampleRate, text },
        [samples.buffer]
      );
    }
  } catch (err) {
    console.warn("[oracle-worker] Kokoro chunk error:", err?.message || err);
  }
}

function splitClauses(text) {
  const clean = sanitizeChunk(text);
  if (!clean) return [];
  const out = [];
  let buf = "";
  for (const part of clean.split(/(?<=[,;—.!?])\s+/)) {
    if (!part) continue;
    buf = buf ? `${buf} ${part}` : part;
    if (buf.length >= 28) {
      out.push(buf);
      buf = "";
    }
  }
  if (buf) out.push(buf);
  return out;
}

async function processNarrate(msg) {
  const { prompt, fallback_text, mode } = msg;
  const utteranceId = ++currentUtteranceId;

  let ttsChain = Promise.resolve();
  let spokenAnyClause = false;
  const enqueueClause = (clause) => {
    const clean = sanitizeChunk(clause);
    if (!clean || clean.length < 3 || utteranceId !== currentUtteranceId) return;
    spokenAnyClause = true;
    ttsChain = ttsChain.then(() => synthesizeAndPostChunk(clean, mode, utteranceId));
  };

  if (llmEnabled && llmReady && llmPipe && transformers?.TextStreamer) {
    try {
      const systemPrompt =
        mode === "Subdecadence"
          ? "You are the occult archive voice of the CCRU Numogram. Reply in ONE short, clear, ominous English sentence (under 18 words) about nine-sum syzygies and Lemurian time-sorcery. No markdown."
          : "You are the occult archive voice of the CCRU and the Architectonic Order of the Eschaton. Reply in ONE short, clear, eerie English sentence (under 18 words) about the Atlantean Cross and decimal fate. No markdown.";

      const messages = [
        { role: "system", content: systemPrompt },
        { role: "user", content: prompt },
      ];

      let rawAccum = "";
      let flushedLen = 0;
      let hitSentenceEnd = false;
      let lastSubPost = 0;

      const streamer = new transformers.TextStreamer(llmPipe.tokenizer, {
        skip_prompt: true,
        skip_special_tokens: true,
        callback_function: (token) => {
          if (utteranceId !== currentUtteranceId || hitSentenceEnd) return;
          rawAccum += token;
          const cleanNow = sanitizeChunk(rawAccum);
          if (!cleanNow) return;

          // Throttle subtitle updates to ~10 Hz to avoid main-thread UI churn
          const now = performance.now();
          if (now - lastSubPost >= 100) {
            lastSubPost = now;
            self.postMessage({ type: "subtitle", text: cleanNow });
          }

          const unFlushed = cleanNow.slice(flushedLen).trim();
          const boundary = unFlushed.match(/^(.{24,}?[,;—.!?])(?:\s|$)/);
          if (boundary) {
            const clause = boundary[1].trim();
            flushedLen = cleanNow.indexOf(clause, flushedLen) + clause.length;
            enqueueClause(clause);
            if (/[.!?]$/.test(clause)) {
              hitSentenceEnd = true;
            }
          }
        },
      });

      await llmPipe(messages, {
        max_new_tokens: 48,
        temperature: 0.4,
        top_p: 0.85,
        repetition_penalty: 1.15,
        do_sample: true,
        return_full_text: false,
        streamer,
      });

      if (utteranceId === currentUtteranceId) {
        let finalClean = sanitizeChunk(rawAccum).slice(0, 260);
        const complete = finalClean.match(/^[\s\S]*[.!?](?=\s|$)/);
        if (complete && complete[0].length >= 20) {
          finalClean = complete[0].trim();
        }
        if (finalClean.length >= 10) {
          self.postMessage({ type: "subtitle", text: finalClean });
          const tail = finalClean.slice(flushedLen).trim();
          if (tail && !hitSentenceEnd) {
            enqueueClause(tail);
          }
        }
      }
    } catch (err) {
      console.warn("[oracle-worker] LLM stream error:", err?.message || err);
    }
  }

  if (!spokenAnyClause && utteranceId === currentUtteranceId) {
    const cleanFallback = sanitizeChunk(fallback_text);
    self.postMessage({ type: "subtitle", text: cleanFallback });
    for (const clause of splitClauses(cleanFallback)) {
      enqueueClause(clause);
    }
  }

  await ttsChain;
}

async function drainQueue() {
  if (busy) return;
  busy = true;
  try {
    while (pendingNarrate) {
      const next = pendingNarrate;
      pendingNarrate = null;
      await processNarrate(next);
    }
  } finally {
    busy = false;
  }
}

self.onmessage = (ev) => {
  const msg = ev.data;
  if (!msg || typeof msg !== "object") return;
  if (msg.type === "init") {
    initModels(Boolean(msg.use_llm));
  } else if (msg.type === "set_llm") {
    if (msg.enabled) {
      llmEnabled = true;
      loadLocalLlm();
    } else {
      unloadLocalLlm();
    }
  } else if (msg.type === "narrate") {
    pendingNarrate = msg;
    if (ttsReady) {
      drainQueue();
    } else if (msg.fallback_text) {
      self.postMessage({ type: "subtitle", text: sanitizeChunk(msg.fallback_text) });
    }
  }
};
