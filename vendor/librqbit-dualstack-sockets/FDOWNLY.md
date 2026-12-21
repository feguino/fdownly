# Why this copy is here

This is [librqbit-dualstack-sockets](https://github.com/ikatson/librqbit-dualstack-sockets)
0.7.0 (Apache-2.0, see `LICENSE`), which librqbit opens its sockets with.

One thing is changed: `src/bind_device.rs` can bind a socket to a network
adapter on Windows, where the original returns "not supported". FDownly needs
it so that torrents keep to the adapter chosen in Settings. The original's
tests are left out; FDownly's are in `crates/fdownly-core/src/network.rs`.

The workspace's `Cargo.toml` puts this copy in place with `[patch.crates-io]`.
When librqbit moves to another version of the crate, copy that version here and
make the change again, or remove this folder if it supports Windows by then.
