use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

use crate::engine::Engine;

pub struct AudioOut {
    _stream: cpal::Stream,
    pub sample_rate: f32,
}

pub fn default_output_sample_rate() -> Result<f32, Box<dyn std::error::Error>> {
    let host = cpal::default_host();
    let device = host
        .default_output_device()
        .ok_or("no default output device")?;
    Ok(device.default_output_config()?.sample_rate().0 as f32)
}

pub fn start(mut engine: Engine) -> Result<AudioOut, Box<dyn std::error::Error>> {
    let host = cpal::default_host();
    let device = host
        .default_output_device()
        .ok_or("no default output device")?;
    let supported = device.default_output_config()?;
    let sample_rate = supported.sample_rate().0 as f32;
    let channels = supported.channels() as usize;
    let config: cpal::StreamConfig = supported.into();

    let err_fn = |e| eprintln!("audio stream error: {e}");
    let mut mono: Vec<f32> = Vec::new();

    let stream = device.build_output_stream(
        &config,
        move |data: &mut [f32], _: &cpal::OutputCallbackInfo| {
            let frames = data.len() / channels;
            if mono.len() < frames {
                mono.resize(frames, 0.0);
            }
            let m = &mut mono[..frames];

            engine.process_block(m);

            for (i, frame) in data.chunks_mut(channels).enumerate() {
                for s in frame.iter_mut() {
                    *s = m[i];
                }
            }
        },
        err_fn,
        None,
    )?;

    stream.play()?;
    Ok(AudioOut {
        _stream: stream,
        sample_rate,
    })
}
