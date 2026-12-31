//! His voice on Windows, through the oldest way there is: it takes any rate and follows the speaker somebody chooses.

use std::collections::VecDeque;
use std::time::Instant;

use windows::Win32::Media::Audio::*;
use windows::core::PSTR;

use super::ear::{self, Ear};
use crate::sound::{AHEAD, LETS_GO, Mic, Sound};

const HEAD: u32 = size_of::<WAVEHDR>() as u32;

/// One piece on its way: Windows writes into the head when it was heard, so both stay where they are until then.
struct Piece {
    head: Box<WAVEHDR>,
    _samples: Vec<u8>,
}

struct Playing {
    out: HWAVEOUT,
    rate: u32,
    pieces: VecDeque<Piece>,
    started: bool,
    ahead: f32,
    last: Instant,
}

impl Playing {
    /// Lets go of what was heard.
    fn sweep(&mut self) {
        while self.pieces.front().is_some_and(|p| unsafe { (&raw const p.head.dwFlags).read_volatile() } & WHDR_DONE != 0) {
            if let Some(mut piece) = self.pieces.pop_front() {
                unsafe { waveOutUnprepareHeader(self.out, &mut *piece.head, HEAD) };
            }
        }
    }
}

impl Drop for Playing {
    fn drop(&mut self) {
        unsafe { waveOutReset(self.out) };
        self.sweep();
        unsafe { waveOutClose(self.out) };
    }
}

#[derive(Default)]
pub struct Speaker {
    playing: Option<Playing>,
    ear: Option<Ear>,
}

impl Speaker {
    fn open(rate: u32) -> Option<Playing> {
        let format =
            WAVEFORMATEX { wFormatTag: WAVE_FORMAT_PCM as u16, nChannels: 1, nSamplesPerSec: rate, nAvgBytesPerSec: rate * 2, nBlockAlign: 2, wBitsPerSample: 16, cbSize: 0 };
        let mut out = HWAVEOUT::default();
        let opened = unsafe { waveOutOpen(Some(&mut out), WAVE_MAPPER, &format, None, None, CALLBACK_NULL) };
        (opened == 0).then(|| {
            // It begins once enough is there.
            unsafe { waveOutPause(out) };
            Playing { out, rate, pieces: VecDeque::new(), started: false, ahead: 0.0, last: Instant::now() }
        })
    }
}

impl Sound for Speaker {
    fn play(&mut self, rate: u32, samples: &[u8]) {
        if self.playing.as_ref().is_some_and(|p| p.rate != rate) {
            self.playing = None;
        }
        if self.playing.is_none() {
            self.playing = Speaker::open(rate);
        }
        let Some(playing) = &mut self.playing else { return };
        let mut samples = samples[..samples.len() & !1].to_vec();
        if samples.is_empty() {
            return;
        }
        if !playing.started && playing.ahead == 0.0 {
            playing.last = Instant::now();
        }
        playing.ahead += samples.len() as f32 / 2.0 / rate as f32;
        let mut head = Box::new(WAVEHDR { lpData: PSTR(samples.as_mut_ptr()), dwBufferLength: samples.len() as u32, ..Default::default() });
        let taken = unsafe { waveOutPrepareHeader(playing.out, &mut *head, HEAD) == 0 && waveOutWrite(playing.out, &mut *head, HEAD) == 0 };
        if taken {
            playing.pieces.push_back(Piece { head, _samples: samples });
        }
        self.tick();
    }

    fn hush(&mut self) {
        self.playing = None;
    }

    fn plays(&self) -> bool {
        self.playing.as_ref().is_some_and(|p| p.pieces.iter().any(|p| unsafe { (&raw const p.head.dwFlags).read_volatile() } & WHDR_DONE == 0))
    }

    fn tick(&mut self) {
        let plays = self.plays();
        let Some(playing) = &mut self.playing else { return };
        playing.sweep();
        let since = playing.last.elapsed().as_secs_f32();
        if !playing.started && (playing.ahead >= AHEAD || since >= AHEAD) {
            playing.started = true;
            unsafe { waveOutRestart(playing.out) };
        } else if plays {
            playing.last = if playing.started { Instant::now() } else { playing.last };
        } else if since > LETS_GO {
            self.playing = None;
        }
    }
    fn is_recorded(&self) -> bool {
        ear::is_recorded()
    }

    fn listen(&mut self, on: bool) {
        match &self.ear {
            Some(ear) if ear.is_wanted() == on => {}
            // It stays to say when the microphone is closed.
            Some(ear) if !on => ear.close(),
            None if !on => {}
            _ => self.ear = Some(Ear::open()),
        }
    }

    fn mic(&self) -> Mic {
        self.ear.as_ref().map_or(Mic::Closed, Ear::mic)
    }
}
