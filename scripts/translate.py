"""Transient Argos model worker. No downloads, logs, or persistent history."""
from pathlib import Path
import os, sys, re
import ctranslate2
import sentencepiece

sys.stdin.reconfigure(encoding="utf-8")
sys.stdout.reconfigure(encoding="utf-8")
pair = {"zh": "en_zh", "en": "zh_en"}[sys.argv[1]]
folder = Path(os.environ["GLINT_MODELS"]) / f"translate-{pair}-1_9"
tokenizer = sentencepiece.SentencePieceProcessor(model_file=str(folder / "sentencepiece.model"))
model = ctranslate2.Translator(str(folder / "model"), device="cpu", compute_type="int8", intra_threads=3)
for line in sys.stdin.read().splitlines():
    chunks = []
    for sentence in re.split(r'(?<=[。！？])|(?<=[.!?])\s+', line.strip()):
        tokens = tokenizer.encode(sentence, out_type=str)
        chunks += [tokens[i:i+160] for i in range(0,len(tokens),160)]
    results = model.translate_batch(chunks, beam_size=3, max_decoding_length=384, max_batch_size=8)
    print((' ' if pair == 'zh_en' else '').join(''.join(r.hypotheses[0]).replace('▁',' ').strip() for r in results))
