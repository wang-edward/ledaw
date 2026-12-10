# ledaw

run
```sh
cargo app        # run desktop app
cargo cm4        # run cm4 app
cargo fw         # flash firmware from cm4
```

test
```sh
cargo test       # run unit tests
cargo hil        # run hil test
```

connect to cm4
```
screen /dev/tty.usbmodem* 115200
```

lint
```sh
cargo f          # run format check
cargo l          # run clippy
cargo l-fw       # run clippy on firmware
```

profile (needs `cargo install flamegraph`, writes flamegraph.svg)
```sh
cargo flame ledaw          # profile the desktop app while you use it
cargo flame fuzz -- 1      # profile fuzz seed 1
```

mutation test (needs `cargo install cargo-mutants`; lists code changes no test notices)
```sh
cargo mutants -p ledaw
```

## Firmware

see [`firmware/README.md`](firmware/README.md) for flashing the rp2350.

## pics
<img width="624" height="652" alt="Screenshot 2026-03-18 at 12 51 28 AM" src="https://github.com/user-attachments/assets/21b99671-06a6-4e23-bf77-3efe01ce5a65" />
<img width="624" height="652" alt="Screenshot 2026-03-18 at 12 51 50 AM" src="https://github.com/user-attachments/assets/0f78a561-713b-41d4-afca-ff4cd20b876a" />
<img width="624" height="652" alt="Screenshot 2026-03-18 at 12 52 29 AM" src="https://github.com/user-attachments/assets/0fae416f-4942-49c6-9abd-050148f576ba" />

## Video demo
[![video demo](https://img.youtube.com/vi/XMdhAa6qCPk/0.jpg)](https://www.youtube.com/watch?v=XMdhAa6qCPk)

## Video demo 2 (art project)
[![art demo](https://img.youtube.com/vi/T37_Ot39h1g/0.jpg)](https://www.youtube.com/watch?v=T37_Ot39h1g)
