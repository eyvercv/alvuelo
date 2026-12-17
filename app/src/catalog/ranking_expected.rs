const EXPECTED: &[(&[&str], &[(&str, Role)])] = &[
    (&["es"], &[("parakeet-ultra", Role::Recommended), ("cohere-transcribe-2.0", Role::Accurate)]),
    (&["en"], &[("parakeet-unified-en-0.6b", Role::Recommended), ("Qwen3-ASR-1.7B", Role::Accurate)]),
    (&["es", "en"], &[("cohere-transcribe-2.0-nano", Role::Recommended), ("parakeet-ultra", Role::Faster), ("cohere-transcribe-2.0", Role::Accurate)]),
    (&["zh", "en"], &[("cohere-transcribe-2.0", Role::Recommended), ("cohere-transcribe-2.0-nano", Role::Faster), ("Qwen3-ASR-1.7B", Role::Accurate)]),
    (&["ja"], &[("Fun-ASR-MLT-Nano-2512", Role::Recommended), ("cohere-transcribe-2.0-nano", Role::Faster)]),
    (&["ga", "en"], &[("Fun-ASR-MLT-Nano-2512", Role::Recommended)]),
    (&["de", "fr", "it"], &[("parakeet-ultra", Role::Recommended), ("cohere-transcribe-2.0-nano", Role::Faster), ("cohere-transcribe-2.0", Role::Accurate)]),
    (&["ar"], &[("cohere-transcribe-2.0-nano", Role::Recommended), ("cohere-transcribe-2.0", Role::Accurate)]),
    (&["hi", "en"], &[("nemotron-3.5-asr-streaming-0.6b", Role::Recommended), ("Qwen3-ASR-1.7B", Role::Accurate)]),
    (&["ne"], &[("whisper-large-v3", Role::Recommended)]),
];
