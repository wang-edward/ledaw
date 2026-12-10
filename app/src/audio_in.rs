use std::sync::{Arc, Mutex};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

use crate::audio::Sample;
use crate::session::InputBuffer;

pub struct AudioIn {
    _stream: cpal::Stream,
}

pub fn start(input: Arc<Mutex<InputBuffer>>) -> Result<AudioIn, Box<dyn std::error::Error>> {
    let host = cpal::default_host();
    let device = host
        .default_input_device()
        .ok_or("no default input device")?;
    let supported = device.default_input_config()?;
    let sample_rate = supported.sample_rate().0 as f32;
    let channels = supported.channels() as usize;
    let config: cpal::StreamConfig = supported.clone().into();
    let err_fn = |error| eprintln!("audio input error: {error}");
    input.lock().unwrap().sample_rate = sample_rate;

    let stream = match supported.sample_format() {
        cpal::SampleFormat::F32 => device.build_input_stream(
            &config,
            move |data: &[f32], _| record(&input, data, channels, |sample| *sample),
            err_fn,
            None,
        )?,
        cpal::SampleFormat::I16 => device.build_input_stream(
            &config,
            move |data: &[i16], _| {
                record(&input, data, channels, |sample| {
                    *sample as f32 / i16::MAX as f32
                });
            },
            err_fn,
            None,
        )?,
        cpal::SampleFormat::U16 => device.build_input_stream(
            &config,
            move |data: &[u16], _| {
                record(&input, data, channels, |sample| {
                    (*sample as f32 / u16::MAX as f32) * 2.0 - 1.0
                });
            },
            err_fn,
            None,
        )?,
        format => {
            return Err(
                std::io::Error::other(format!("unsupported input format: {format:?}")).into(),
            );
        }
    };

    stream.play()?;
    Ok(AudioIn { _stream: stream })
}

fn record<T>(
    input: &Arc<Mutex<InputBuffer>>,
    data: &[T],
    channels: usize,
    convert: impl Fn(&T) -> Sample,
) {
    let mut input = input.lock().unwrap();
    for frame in data.chunks(channels.max(1)) {
        input
            .samples
            .push(frame.iter().map(&convert).sum::<Sample>() / frame.len() as Sample);
    }
}
