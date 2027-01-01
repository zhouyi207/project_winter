use crate::{
    menu::{Desk, Mode},
    session,
};
use bevy::{prelude::*, window::PrimaryWindow};
use cpal::{
    FromSample, Sample, SampleFormat, SizedSample,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};
use crossbeam_queue::ArrayQueue;
use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error};
use std::{
    collections::VecDeque,
    mem,
    sync::{
        Arc,
        atomic::{AtomicU8, Ordering::Relaxed},
        mpsc::{SyncSender, TrySendError, sync_channel},
    },
    thread,
};
use winter_controls::{ActionState, Key, Settings};
use winter_sim::{
    game::{Game, Phase, SEATS},
    social,
};

pub fn plugin(app: &mut App) {
    app.init_resource::<Voice>()
        .add_systems(Update, update.after(session::update));
}

// Mono G.711 µ-law. One session broadcast carries at most 1/15 s, including
// when all three remote players are speaking: the host mixes per listener.
const RATE: u32 = 12_000;
const BLOCK: usize = RATE as usize / 15;
const BACKLOG: usize = 3;

fn encode(sample: f32) -> u8 {
    let pcm = (sample * 32768.) as i32;
    let sign = if pcm < 0 { 0x80 } else { 0 };
    let biased = pcm.unsigned_abs().min(32635) + 132;
    let exponent = biased.ilog2() - 7;
    let mantissa = (biased >> (exponent + 3)) & 15;
    !(sign | (exponent << 4) | mantissa) as u8
}

fn decode(byte: u8) -> f32 {
    let bits = !byte;
    let magnitude = (((bits as i32 & 15) * 8 + 132) << ((bits >> 4) & 7)) - 132;
    let signed = if bits & 0x80 == 0 {
        magnitude
    } else {
        -magnitude
    };
    signed as f32 / 32768.
}

struct Samples {
    bytes: [u8; BLOCK],
    len: usize,
}

impl Default for Samples {
    fn default() -> Self {
        Self {
            bytes: [0; BLOCK],
            len: 0,
        }
    }
}

impl Samples {
    fn slice(&self) -> &[u8] {
        &self.bytes[..self.len]
    }
}

impl Serialize for Samples {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_bytes(self.slice())
    }
}

impl<'de> Deserialize<'de> for Samples {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        // Borrow the postcard frame: even a forged length cannot reserve heap.
        let bytes = <&[u8]>::deserialize(deserializer)?;
        if bytes.len() > BLOCK {
            return Err(D::Error::custom("oversized voice block"));
        }
        let mut samples = Self::default();
        samples.bytes[..bytes.len()].copy_from_slice(bytes);
        samples.len = bytes.len();
        Ok(samples)
    }
}

#[derive(Default, Serialize, Deserialize)]
pub struct Packet {
    radio: bool,
    samples: Samples,
}

#[derive(Default, Serialize, Deserialize)]
pub struct Mix(Samples);

#[derive(Resource, Default)]
pub struct Voice {
    incoming: [VecDeque<Packet>; SEATS],
    outgoing: [Mix; SEATS],
    devices: Devices,
    radio: bool,
    tail: Packet,
    hint: String,
    notice: &'static str,
}

impl Voice {
    pub fn packet(&mut self) -> Packet {
        if self.tail.samples.len != 0 {
            return mem::take(&mut self.tail);
        }
        let Some(mic) = &self.devices.lines[MIC] else {
            return Packet::default();
        };
        let mut packet = Packet {
            radio: self.radio,
            ..default()
        };
        for byte in &mut packet.samples.bytes {
            let Some(value) = mic.queue.pop() else { break };
            *byte = value;
            packet.samples.len += 1;
        }
        packet
    }

    pub fn receive(&mut self, mix: Mix) {
        let Some(speaker) = &self.devices.lines[SPEAKER] else {
            return;
        };
        if mix.0.len == 0 || speaker.state.load(Relaxed) == FAILED {
            return;
        }
        // A little pre-roll absorbs render jitter without delaying short words
        // until a second packet arrives. Under backpressure keep recent speech.
        if speaker.queue.is_empty() {
            for _ in 0..BLOCK / 2 {
                speaker.queue.force_push(encode(0.));
            }
        }
        for &sample in mix.0.slice() {
            speaker.queue.force_push(sample);
        }
    }

    pub fn input(&mut self, peer: usize, packet: Packet) {
        if peer == 0 || peer >= SEATS || packet.samples.len == 0 {
            return;
        }
        let queue = &mut self.incoming[peer];
        if queue.len() == BACKLOG {
            queue.pop_front();
        }
        queue.push_back(packet);
    }

    pub fn route(&mut self, g: &Game) {
        if g.phase != Phase::Playing {
            self.reset();
            return;
        }
        for mix in &mut self.outgoing {
            mix.0.len = 0;
        }
        if self.devices.lines[MIC].is_none()
            && self.tail.samples.len == 0
            && self.incoming.iter().all(VecDeque::is_empty)
        {
            return;
        }
        let mut sums = [[0.; BLOCK]; SEATS];
        for from in 0..SEATS {
            if !g.humans[from] {
                self.incoming[from].clear();
                continue;
            }
            let packet = if from == 0 {
                self.packet()
            } else if let Some(packet) = self.incoming[from].pop_front() {
                packet
            } else {
                continue;
            };
            if packet.samples.len == 0 {
                continue;
            }
            // No client-supplied seat, gain, or listener list. Never send the
            // unattenuated sources alongside the mix, even for a muted host.
            for (to, sum) in sums.iter_mut().enumerate() {
                if to == from || !g.humans[to] {
                    continue;
                }
                let gain = social::gain(g, from, to, packet.radio);
                if gain <= 0. {
                    continue;
                }
                let mix = &mut self.outgoing[to].0;
                mix.len = mix.len.max(packet.samples.len);
                for (dst, &sample) in sum.iter_mut().zip(packet.samples.slice()) {
                    *dst += decode(sample) * gain;
                }
            }
        }
        for (mix, sum) in self.outgoing.iter_mut().zip(&sums) {
            for (byte, &value) in mix.0.bytes[..mix.0.len].iter_mut().zip(sum) {
                *byte = encode(value);
            }
        }
        let local = self.output(0);
        self.receive(local);
    }

    pub fn output(&mut self, peer: usize) -> Mix {
        self.outgoing
            .get_mut(peer)
            .map(mem::take)
            .unwrap_or_default()
    }

    pub fn reset(&mut self) {
        for queue in &mut self.incoming {
            queue.clear();
        }
        for mix in &mut self.outgoing {
            mix.0.len = 0;
        }
        self.local(None, None, false);
        self.notice = "";
    }

    fn local(&mut self, listen: Option<u8>, talk: Option<u8>, radio: bool) {
        if listen.is_none() {
            self.tail.samples.len = 0;
        } else if self.devices.lines[MIC].is_some() && (talk.is_none() || radio != self.radio) {
            // Keep the final fractional block on key-up, labelled with the
            // previous channel. A mute or round change discards it instead.
            self.tail = self.packet();
        }
        if self.radio != radio {
            self.devices.set(MIC, None);
        }
        self.radio = radio;
        self.devices.set(MIC, talk);
        self.devices.set(SPEAKER, listen);
        self.devices.apply();
    }

    pub fn status(&self) -> &str {
        if !self.notice.is_empty() {
            return self.notice;
        }
        if self.devices.offline {
            return "语音设备不可用";
        }
        let Some(speaker) = &self.devices.lines[SPEAKER] else {
            return "";
        };
        match speaker.state.load(Relaxed) {
            FAILED => return "播放设备不可用 · 语音关闭",
            OPENING => return "正在连接播放设备",
            _ => {}
        }
        let Some(mic) = &self.devices.lines[MIC] else {
            return &self.hint;
        };
        match mic.state.load(Relaxed) {
            FAILED => "麦克风不可用 · 仅收听",
            LIVE if self.radio => "无线电发话中",
            LIVE => "近距离发话中",
            _ => "正在开启麦克风",
        }
    }
}

fn update(
    mut voice: ResMut<Voice>,
    desk: Res<Desk>,
    game: Res<Game>,
    prefs: Res<Settings>,
    keys: Single<&ActionState<Key>>,
    windows: Query<&Window, With<PrimaryWindow>>,
) {
    let online = matches!(desk.mode, Mode::Host | Mode::Guest) && game.phase == Phase::Playing;
    let audio = prefs.audio;
    if !online || prefs.muted || !audio.voice {
        if prefs.is_changed() && !voice.hint.is_empty() {
            voice.hint.clear();
        }
        if voice.devices.dirty
            || voice.tail.samples.len != 0
            || voice.devices.lines.iter().any(Option::is_some)
        {
            voice.local(None, None, false);
        }
        let notice = if !online {
            ""
        } else if prefs.muted {
            "语音已静音"
        } else {
            "语音已关闭"
        };
        if voice.notice != notice {
            voice.notice = notice;
        }
        return;
    }
    if prefs.is_changed() || voice.hint.is_empty() {
        voice.hint = if audio.microphone == 0 {
            "麦克风静音 · 仅收听".into()
        } else {
            format!(
                "按住 {} 近讲 · {} 无线电",
                prefs.binding_label(Key::Talk),
                prefs.binding_label(Key::Transmit)
            )
        };
    }
    let focused = windows.single().is_ok_and(|window| window.focused);
    let ready = voice.devices.lines[SPEAKER]
        .as_ref()
        .is_some_and(|l| l.state.load(Relaxed) == LIVE);
    let enabled = audio.microphone > 0 && focused && ready && !desk.overlay_open();
    let radio = enabled && keys.pressed(&Key::Transmit);
    let blocked = radio && !social::radio_active(&game, desk.me);
    // Never reinterpret an unavailable radio as permission to speak locally.
    let notice = if blocked { "无线电不可用" } else { "" };
    if voice.notice != notice {
        voice.notice = notice;
    }
    let talk = enabled && !blocked && (radio || keys.pressed(&Key::Talk));
    if !voice.devices.offline
        && (prefs.is_changed()
            || voice.devices.dirty
            || voice.devices.lines[SPEAKER].is_none()
            || voice.devices.lines[MIC].is_some() != talk
            || voice.radio != radio)
    {
        voice.local(
            Some(audio.playback),
            talk.then_some(audio.microphone),
            radio,
        );
    }
}

const MIC: usize = 0;
const SPEAKER: usize = 1;
const OPENING: u8 = 0;
const LIVE: u8 = 1;
const FAILED: u8 = 2;
const STOPPED: u8 = 3;

struct Line {
    state: AtomicU8,
    volume: AtomicU8,
    queue: ArrayQueue<u8>,
}

impl Line {
    fn new(volume: u8) -> Self {
        Self {
            state: AtomicU8::new(OPENING),
            volume: AtomicU8::new(volume),
            queue: ArrayQueue::new(BLOCK * BACKLOG),
        }
    }

    fn gain(&self) -> f32 {
        f32::from(self.volume.load(Relaxed)) / 100.
    }
}

type Lines = [Option<Arc<Line>>; 2];

// Device enumeration, opening and stream destruction can block on ALSA. Only
// this worker touches stream handles; callbacks use bounded, lock-free queues.
#[derive(Default)]
struct Devices {
    lines: Lines,
    worker: Option<SyncSender<Lines>>,
    dirty: bool,
    offline: bool,
}

impl Devices {
    fn set(&mut self, index: usize, volume: Option<u8>) {
        if self.offline {
            return;
        }
        if let Some(volume) = volume {
            if let Some(line) = &self.lines[index] {
                line.volume.store(volume, Relaxed);
                return;
            }
            self.lines[index] = Some(Arc::new(Line::new(volume)));
        } else if let Some(line) = self.lines[index].take() {
            line.state.store(STOPPED, Relaxed);
        } else {
            return;
        }
        self.dirty = true;
    }

    fn apply(&mut self) {
        if !self.dirty {
            return;
        }
        if self.worker.is_none() {
            let (tx, rx) = sync_channel::<Lines>(1);
            if thread::Builder::new()
                .name("voice".into())
                .spawn(move || manage(rx))
                .is_ok()
            {
                self.worker = Some(tx);
            }
        }
        self.dirty = false;
        if let Some(worker) = &self.worker {
            match worker.try_send(self.lines.clone()) {
                Ok(()) => return,
                // Coalesce transitions rather than block the game or accumulate
                // commands. Stopped lines cannot be revived by queued requests.
                Err(TrySendError::Full(_)) => {
                    self.dirty = true;
                    return;
                }
                Err(TrySendError::Disconnected(_)) => {}
            }
        }
        self.offline = true;
        self.lines = default();
    }
}

fn manage(requests: std::sync::mpsc::Receiver<Lines>) {
    let mut streams = [None, None];
    for request in requests {
        for (index, line) in request.into_iter().enumerate() {
            let stream = &mut streams[index];
            let Some(line) = line else {
                *stream = None;
                continue;
            };
            if line.state.load(Relaxed) == LIVE {
                continue;
            }
            *stream = None;
            if line.state.load(Relaxed) != OPENING {
                continue;
            }
            let opened = open(&line, index == MIC);
            let next = if opened.is_some() { LIVE } else { FAILED };
            if line
                .state
                .compare_exchange(OPENING, next, Relaxed, Relaxed)
                .is_ok()
            {
                *stream = opened;
            }
        }
    }
}

fn open(line: &Arc<Line>, input: bool) -> Option<cpal::Stream> {
    let host = cpal::default_host();
    let (device, config) = if input {
        let device = host.default_input_device()?;
        let config = device.default_input_config().ok()?;
        (device, config)
    } else {
        let device = host.default_output_device()?;
        let config = device.default_output_config().ok()?;
        (device, config)
    };
    let format = config.sample_format();
    let mut config = config.config();
    config.buffer_size = cpal::BufferSize::Fixed(config.sample_rate / 100);
    if line.state.load(Relaxed) != OPENING {
        return None;
    }
    let stream = match format {
        SampleFormat::F32 => stream::<f32>,
        SampleFormat::I16 => stream::<i16>,
        SampleFormat::U16 => stream::<u16>,
        SampleFormat::U24 => stream::<cpal::U24>,
        SampleFormat::I24 => stream::<cpal::I24>,
        SampleFormat::I32 => stream::<i32>,
        SampleFormat::U32 => stream::<u32>,
        SampleFormat::I8 => stream::<i8>,
        SampleFormat::U8 => stream::<u8>,
        SampleFormat::F64 => stream::<f64>,
        SampleFormat::I64 => stream::<i64>,
        SampleFormat::U64 => stream::<u64>,
        _ => return None,
    }(&device, &config, line, input)
    .ok()?;
    if line.state.load(Relaxed) != OPENING {
        return None;
    }
    stream.play().ok()?;
    Some(stream)
}

fn stream<T>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    line: &Arc<Line>,
    input: bool,
) -> Result<cpal::Stream, cpal::BuildStreamError>
where
    T: SizedSample + FromSample<f32>,
    f32: FromSample<T>,
{
    let channels = config.channels as usize;
    let rate = config.sample_rate;
    let state = Arc::clone(line);
    let error = move |error| {
        if error != cpal::StreamError::BufferUnderrun {
            state.state.store(FAILED, Relaxed);
        }
    };
    let line = Arc::clone(line);
    if input {
        let mut resampler = Capture::default();
        device.build_input_stream(
            config,
            move |data: &[T], _| {
                if line.state.load(Relaxed) == LIVE {
                    resampler.push(data, channels, rate, &line);
                }
            },
            error,
            None,
        )
    } else {
        let mut resampler = Playback::default();
        device.build_output_stream(
            config,
            move |data: &mut [T], _| {
                if line.state.load(Relaxed) == LIVE {
                    resampler.fill(data, channels, rate, &line);
                } else {
                    data.fill(T::EQUILIBRIUM);
                }
            },
            error,
            None,
        )
    }
}

// Integrate each source frame over its overlap with a wire sample. Integer
// phase survives non-integral device rates and arbitrary callback boundaries.
#[derive(Default)]
struct Capture {
    phase: u32,
    sum: f32,
}

impl Capture {
    fn push<T: Sample>(&mut self, data: &[T], channels: usize, rate: u32, line: &Line)
    where
        f32: FromSample<T>,
    {
        let gain = line.gain();
        for frame in data.chunks_exact(channels) {
            let mono = frame.iter().map(|&x| f32::from_sample(x)).sum::<f32>() / channels as f32;
            let mut left = RATE;
            while left != 0 {
                let count = left.min(rate - self.phase);
                self.sum += mono * count as f32;
                left -= count;
                self.phase += count;
                if self.phase == rate {
                    line.queue.force_push(encode(self.sum / rate as f32 * gain));
                    self.phase = 0;
                    self.sum = 0.;
                }
            }
        }
    }
}

#[derive(Default)]
struct Playback {
    phase: u32,
    a: f32,
    b: f32,
}

impl Playback {
    fn fill<T: Sample + FromSample<f32>>(
        &mut self,
        data: &mut [T],
        channels: usize,
        rate: u32,
        line: &Line,
    ) {
        let gain = line.gain();
        for frame in data.chunks_exact_mut(channels) {
            let sample = self.a + (self.b - self.a) * (self.phase as f32 / rate as f32);
            frame.fill(T::from_sample(sample * gain));
            self.phase += RATE;
            while self.phase >= rate {
                self.phase -= rate;
                self.a = self.b;
                self.b = line.queue.pop().map_or(0., decode);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stereo_capture_to_attenuated_playback_across_two_device_rates() {
        // Feed the callback path directly; no OS device or worker is started.
        let mut sender = Voice::default();
        let mic = Arc::new(Line::new(100));
        sender.devices.lines[MIC] = Some(Arc::clone(&mic));
        let mut capture = Capture::default();
        let mut input = [[0.75_f32, -0.25]; 2940];
        input[1470..].fill([-0.75, 0.25]);
        for chunk in input.chunks(127) {
            capture.push(chunk.as_flattened(), 2, 44100, &mic);
        }
        let uplink = postcard::to_stdvec(&sender.packet()).unwrap();

        let mut game = Game::lobby();
        game.phase = Phase::Playing;
        game.humans.fill(true);
        game.players[1].pos = vec2(20., 20.);
        game.players[3].pos = vec2(-60., -40.);
        let gain = (1..30)
            .find_map(|distance| {
                game.players[2].pos = vec2(20. + distance as f32, 20.);
                let g = social::gain(&game, 1, 2, false);
                (g > 0.1 && g < 0.95).then_some(g)
            })
            .expect("proximity voice should attenuate with distance");
        let mut host = Voice::default();
        host.input(1, postcard::from_bytes(&uplink).unwrap());
        host.route(&game);
        assert_eq!(host.output(1).0.len, 0, "no echo");
        assert_eq!(host.output(3).0.len, 0, "out of earshot");
        let downlink = postcard::to_stdvec(&host.output(2)).unwrap();
        assert!(downlink.len() <= 2048);

        let mut listener = Voice::default();
        let speaker = Arc::new(Line::new(100));
        listener.devices.lines[SPEAKER] = Some(Arc::clone(&speaker));
        listener.receive(postcard::from_bytes(&downlink).unwrap());
        let mut playback = Playback::default();
        let mut output = [[0_f32; 2]; 4800];
        for chunk in output.chunks_mut(113) {
            playback.fill(chunk.as_flattened_mut(), 2, 48000, &speaker);
        }
        // Ignore interpolation at the three edges of the 33 ms plateaus.
        for (frames, expected) in [
            (&output[..1590], 0.),
            (&output[1620..3190], 0.25 * gain),
            (&output[3220..], -0.25 * gain),
        ] {
            for &[left, right] in frames {
                assert_eq!(left, right);
                assert!((left - expected).abs() < 0.012);
            }
        }
    }

    #[test]
    fn voice_levels_apply_at_each_device_without_reopening_streams() {
        let mut devices = Devices::default();
        devices.set(MIC, Some(50));
        devices.set(SPEAKER, Some(80));
        let mic = devices.lines[MIC].clone().unwrap();
        let speaker = devices.lines[SPEAKER].clone().unwrap();
        Capture::default().push(&[0.8_f32; 8], 1, RATE, &mic);
        while let Some(sample) = mic.queue.pop() {
            speaker.queue.force_push(sample);
        }
        let mut playback = Playback::default();
        let mut out = [0_f32; 4];
        playback.fill(&mut out, 1, RATE, &speaker);
        assert!((out[3] - 0.32).abs() < 0.01);
        devices.set(SPEAKER, Some(0));
        playback.fill(&mut out, 1, RATE, &speaker);
        assert_eq!(out, [0.; 4]);
    }

    #[test]
    fn restricted_radio_never_falls_back_to_local_voice_or_survives_reset() {
        let mut game = Game::lobby();
        game.phase = Phase::Playing;
        game.humans.fill(true);
        game.players[2].pos = game.players[1].pos;
        let mut host = Voice::default();
        let speech = |radio| Packet {
            radio,
            samples: Samples {
                bytes: [encode(0.4); BLOCK],
                len: BLOCK,
            },
        };
        host.input(1, speech(true));
        host.route(&game);
        assert_eq!(host.output(2).0.len, 0);
        host.input(1, speech(false));
        host.input(1, speech(false));
        host.route(&game);
        assert_eq!(host.output(2).0.len, BLOCK);
        host.reset();
        host.route(&game);
        assert_eq!(host.output(2).0.len, 0);
    }

    #[test]
    fn oversized_and_truncated_voice_blocks_are_rejected() {
        let samples = vec![0xff_u8; BLOCK + 1];
        let uplink = postcard::to_stdvec(&(false, &samples)).unwrap();
        let downlink = postcard::to_stdvec(&samples).unwrap();
        assert!(postcard::from_bytes::<Packet>(&uplink).is_err());
        assert!(postcard::from_bytes::<Mix>(&downlink).is_err());
        let mut truncated = postcard::to_stdvec(&samples[..BLOCK]).unwrap();
        truncated.pop();
        assert!(postcard::from_bytes::<Mix>(&truncated).is_err());
    }
}
