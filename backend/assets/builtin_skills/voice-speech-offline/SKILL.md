---
name: voice-speech-offline
description: Offline text-to-speech and speech-to-text in the terminal with espeak-ng, piper and whisper.cpp, plus tips for clear spoken output and Arabic voice.
license: MIT
status: draft
---

# Offline speech (text-to-speech and transcription)

## Text to speech
- Fast and tiny: `espeak-ng -v ar "النص هنا" -w out.wav` (use `-v en-us` for English; list voices with `espeak-ng --voices`).
- Better quality: `echo "text" | piper --model <voice>.onnx --output_file out.wav` (needs a voice model).
- Convert for sharing: `ffmpeg -i out.wav out.mp3`

## Speech to text
- whisper.cpp: `./main -m ggml-base.bin -f audio.wav -l ar` (first convert: `ffmpeg -i in.m4a -ar 16000 -ac 1 audio.wav`).
- Small models are fast on a phone; larger ones are slow. Say so before starting a long job.

## Writing for the ear
Short sentences, spell out numbers and abbreviations, add punctuation where a pause is wanted, avoid symbols that do not read aloud.

## Notes
- If a tool or model is missing, tell the user the skill needs setup. Do not download anything yourself.
- For cloud quality, the `speech` and `transcribe` skills use the OpenAI API and need a key and network.
