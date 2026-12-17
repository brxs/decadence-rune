// Dedicated Module Web Worker for Decadence Rune Local Voice Oracle.
// Loaded lazily ONLY when the Host user clicks [SUMMON THE ORACLE] (or presses V).
// Features:
// 1. Shader pre-warming during init so the first card play has zero compile lag.
// 2. Clause-level streaming: TextStreamer flushes clauses directly to Kokoro-82M
//    and transfers gapless audio_chunk buffers while the LLM is still generating.

let transformers = null;
let kokoroTts = null;
let llmPipe = null;
let ttsReady = false;
let llmReady = false;
let loadingStarted = false;
let busy = false;
let pendingNarrate = null;
let currentUtteranceId = 0;

let ttsPct = 0;
let llmPct = 0;
let ttsLabel = "KOKORO-82M // STANDBY";
let llmLabel = "LOCAL LLM // STANDBY";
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

  const configs = [
    { dtype: "fp32", device: "webgpu" },
    { dtype: "q8", device: "wasm" },
    { dtype: "q4", device: "wasm" },
  ];
  for (const cfg of configs) {
    const tracker = makeByteProgressTracker((p) => {
      if (p > ttsPct) {
        ttsPct = p;
        ttsLabel = `KOKORO-82M // ${String(p).padStart(2, "0")}%`;
        postProgress();
      }
    });
    try {
      kokoroTts = await KokoroTTS.from_pretrained("onnx-community/Kokoro-82M-v1.0-ONNX", {
        ...cfg,
        progress_callback: tracker,
      });
      // Pre-warm Kokoro WebGPU/WASM shaders during loading bar (zero lag on first card!)
      ttsPct = 97;
      ttsLabel = "KOKORO-82M // WARMING";
      postProgress();
      try {
        await kokoroTts.generate("Ready.", { voice: "bm_george", speed: 1.0 });
      } catch (_) {}
      ttsReady = true;
      return true;
    } catch (err) {
      console.warn("[oracle-worker] Kokoro load failed:", cfg, err?.message || err);
    }
  }
  return false;
}

async function importTransformers() {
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
        return mod;
      }
    } catch (err) {
      console.warn("[oracle-worker] transformers import failed:", url, err?.message || err);
    }
  }
  return null;
}

async function initModels() {
  if (loadingStarted) return;
  loadingStarted = true;
  oracleState = "SUMMONING";
  ttsPct = 2;
  ttsLabel = "KOKORO-82M // FETCHING";
  llmPct = 0;
  llmLabel = "GEMMA3-270M // QUEUED";
  postProgress();

  // 1. Load & pre-warm Kokoro-82M FIRST so neural voice comes online fast
  const okTts = await loadKokoroTts();
  if (okTts) {
    ttsPct = 100;
    ttsLabel = "KOKORO-82M // ONLINE";
    oracleState = "NEURAL";
    postProgress();
    // Speak any pending greeting/event now that Kokoro neural voice is online!
    if (pendingNarrate) {
      drainQueue();
    }
  } else {
    ttsPct = 100;
    ttsLabel = "KOKORO-82M // UNAVAILABLE";
    oracleState = "TEXT_ONLY";
    postProgress();
  }
  llmPct = 1;
  llmLabel = "GEMMA3-270M // FETCHING";
  postProgress();

  // 2. Load & pre-warm fast dense local LLM
  transformers = await importTransformers();
  if (transformers) {
    const llmCandidates = [
      { id: "onnx-community/gemma-3-270m-it-ONNX", tag: "GEMMA3-270M", opts: { dtype: "q4f16", device: "webgpu" } },
      { id: "onnx-community/Qwen3-0.6B-ONNX", tag: "QWEN3-0.6B", opts: { dtype: "q4", device: "webgpu" } },
      { id: "onnx-community/gemma-3-270m-it-ONNX", tag: "GEMMA3-270M", opts: { dtype: "q4", device: "wasm" } },
      { id: "onnx-community/SmolLM2-360M-Instruct", tag: "SMOLLM2-360M", opts: { dtype: "q4", device: "wasm" } },
    ];
    for (const cand of llmCandidates) {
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
        llmPipe = await transformers.pipeline("text-generation", cand.id, {
          ...cand.opts,
          progress_callback: tracker,
        });
        // Pre-warm LLM WebGPU compute shaders with a 1-token dummy pass
        llmPct = 97;
        llmLabel = `${cand.tag} // WARMING`;
        postProgress();
        try {
          await llmPipe([{ role: "user", content: "Ok" }], {
            max_new_tokens: 1,
            do_sample: false,
          });
        } catch (_) {}
        llmReady = true;
        llmPct = 100;
        llmLabel = `${cand.tag} // ONLINE`;
        break;
      } catch (err) {
        console.warn("[oracle-worker] LLM load failed:", cand.id, cand.opts, err?.message || err);
      }
    }
  }

  if (ttsReady && llmReady) {
    oracleState = "LIVE";
  } else if (ttsReady) {
    oracleState = "NEURAL";
    llmPct = 100;
    llmLabel = "CCRU ARCHIVE // READY";
  } else if (llmReady) {
    oracleState = "TEXT_ONLY";
  } else {
    oracleState = "TEXT_ONLY";
    llmPct = 100;
    llmLabel = "CCRU ARCHIVE // READY";
  }
  postProgress();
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

// Split a string into short speakable clauses for low-latency streaming playback
function splitClauses(text) {
  const clean = sanitizeChunk(text);
  if (!clean) return [];
  const out = [];
  let buf = "";
  for (const part of clean.split(/(?<=[,;—.!?])\s+/)) {
    if (!part) continue;
    buf = buf ? `${buf} ${part}` : part;
    if (buf.length >= 26) {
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

  // Background TTS clause queue so TTS runs back-to-back as clauses arrive from LLM
  let ttsChain = Promise.resolve();
  let spokenAnyClause = false;
  const enqueueClause = (clause) => {
    const clean = sanitizeChunk(clause);
    if (!clean || clean.length < 3 || utteranceId !== currentUtteranceId) return;
    spokenAnyClause = true;
    ttsChain = ttsChain.then(() => synthesizeAndPostChunk(clean, mode, utteranceId));
  };

  if (llmReady && llmPipe && transformers?.TextStreamer) {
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

      const streamer = new transformers.TextStreamer(llmPipe.tokenizer, {
        skip_prompt: true,
        skip_special_tokens: true,
        callback_function: (token) => {
          if (utteranceId !== currentUtteranceId || hitSentenceEnd) return;
          rawAccum += token;
          const cleanNow = sanitizeChunk(rawAccum);
          if (!cleanNow) return;

          // Update subtitle live as tokens stream
          self.postMessage({ type: "subtitle", text: cleanNow });

          // Flush clause to Kokoro as soon as a natural boundary arrives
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
        max_new_tokens: 64,
        temperature: 0.4,
        top_p: 0.85,
        repetition_penalty: 1.15,
        do_sample: true,
        return_full_text: false,
        streamer,
      });

      // Flush any trailing remainder after generation completes (avoid mid-sentence cutoffs)
      if (utteranceId === currentUtteranceId) {
        let finalClean = sanitizeChunk(rawAccum).slice(0, 260);
        // If generation ended mid-sentence after a complete sentence, keep only complete sentences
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

  // If LLM wasn't ready or produced nothing, stream clauses from our rich CCRU archive script!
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
    initModels();
  } else if (msg.type === "narrate") {
    // Supersede any older in-flight utterance immediately.
    // Wait until Kokoro neural TTS is online before speaking (never fall back to robotic OS voice).
    pendingNarrate = msg;
    if (ttsReady) {
      drainQueue();
    } else if (msg.fallback_text) {
      self.postMessage({ type: "subtitle", text: sanitizeChunk(msg.fallback_text) });
    }
  }
};
