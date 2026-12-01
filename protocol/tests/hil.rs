#![cfg(feature = "hil")]

use std::io::{BufReader, Read};
use std::time::Duration;

use protocol::{Decoder, Message, State};

#[test]
fn firmware_sends_state() {
    let port = serialport::new("/dev/ttyAMA4", protocol::BAUD)
        .timeout(Duration::from_secs(1))
        .open()
        .unwrap();
    let mut decoder = Decoder::default();
    let msg = BufReader::new(port)
        .bytes()
        .find_map(|b| decoder.push(b.unwrap()));
    assert_eq!(msg, Some(Message::State(State::default())));
}
